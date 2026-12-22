import Foundation
import Network
import Synchronization

/// Offers an update to the old Hako from this Mac, the way a release does on
/// GitHub, and gives it as the check says.
public final class UpdateServer: Sendable {
    /// What an old Hako finds when it looks.
    public enum Offer: Sendable {
        case newer
        /// The version the old Hako has.
        case same
        /// Nothing to read: a release without an update.
        case nothing
    }

    /// What comes of the download.
    public enum Download: String, Sendable, CaseIterable {
        case whole
        /// One byte is not what was signed.
        case altered
        /// The connection closes halfway.
        case cut
        /// Nothing more comes after half of it, and the connection stays open.
        case stalled
        /// The second half comes once the check says so (`release`).
        case held
        /// It is not there.
        case gone
    }

    private struct State {
        var offer: Offer
        var download: Download
        /// The downloads that wait for their second half.
        var held: [NWConnection] = []
        var ready = false
        var failure: String?
    }

    private struct Latest: Codable {
        struct Platform: Codable {
            let url: URL
            let signature: String
        }
        var version: String
        let platforms: [String: Platform]
    }

    /// The version of the old Hako, as `old-hako.json` has it.
    public static let oldVersion = "0.0.1"

    /// The version it offers.
    public let version: String
    private let latest: Latest
    private let archive: Data
    private let port: NWEndpoint.Port
    private let queue = DispatchQueue(label: "update-server")
    private let state: Mutex<State>
    private let listener: NWListener

    /// Serves what `check-update.sh` signed, at the address it says it is at.
    public init(_ offer: Offer, _ download: Download = .whole) throws {
        let environment = ProcessInfo.processInfo.environment
        guard let latestFile = environment["HAKO_UPDATE_LATEST"],
            let archiveFile = environment["HAKO_UPDATE_ARCHIVE"]
        else { throw CheckFailure("HAKO_UPDATE_LATEST and HAKO_UPDATE_ARCHIVE name no update") }
        latest = try JSONDecoder().decode(
            Latest.self, from: Data(contentsOf: URL(fileURLWithPath: latestFile)))
        archive = try Data(contentsOf: URL(fileURLWithPath: archiveFile))
        version = latest.version
        guard let number = latest.platforms.values.first?.url.port,
            let port = NWEndpoint.Port(rawValue: UInt16(number))
        else { throw CheckFailure("\(latestFile) names no port to serve the update at") }
        self.port = port
        state = Mutex(State(offer: offer, download: download))
        let parameters = NWParameters.tcp
        parameters.allowLocalEndpointReuse = true
        parameters.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: port)
        listener = try NWListener(using: parameters)
    }

    /// Starts serving, and waits until it does.
    public func start() async throws {
        listener.stateUpdateHandler = { [self] now in
            state.withLock { state in
                switch now {
                case .ready: state.ready = true
                case .failed(let error): state.failure = "\(error)"
                default: break
                }
            }
        }
        listener.newConnectionHandler = { [self] connection in
            connection.start(queue: queue)
            answer(connection, Data())
        }
        listener.start(queue: queue)
        try await wait(for: "the update is served") {
            try state.withLock { state in
                if let failure = state.failure {
                    throw CheckFailure("the update cannot be served: \(failure)")
                }
                return state.ready
            }
        }
    }

    public func stop() {
        listener.cancel()
    }

    /// What it offers from here on.
    public func offer(_ offer: Offer) {
        state.withLock { $0.offer = offer }
    }

    /// Sends the second half of the downloads that are held, and holds none from
    /// here on.
    public func release() {
        let held = state.withLock { state in
            state.download = .whole
            defer { state.held = [] }
            return state.held
        }
        for connection in held {
            connection.send(
                content: archive.dropFirst(archive.count / 2),
                completion: .contentProcessed { _ in connection.cancel() })
        }
    }

    /// Reads a request until its empty line, and answers it.
    private func answer(_ connection: NWConnection, _ read: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65536) {
            [self] more, _, isComplete, error in
            let read = read + (more ?? Data())
            if read.range(of: Data("\r\n\r\n".utf8)) != nil {
                let path = String(decoding: read, as: UTF8.self).split(separator: " ")[1]
                respond(connection, String(path))
            } else if isComplete || error != nil {
                connection.cancel()
            } else {
                answer(connection, read)
            }
        }
    }

    private func respond(_ connection: NWConnection, _ path: String) {
        let (offer, download) = state.withLock { ($0.offer, $0.download) }
        if path == "/latest.json" {
            var offered = latest
            if offer == .same { offered.version = Self.oldVersion }
            let body = try? JSONEncoder().encode(offered)
            send(connection, offer == .nothing ? nil : body)
        } else {
            switch download {
            case .whole: send(connection, archive)
            case .altered:
                var altered = archive
                altered[altered.count / 2] ^= 1
                send(connection, altered)
            case .cut: send(connection, archive, half: true)
            case .stalled: send(connection, archive, half: true, open: true)
            case .held:
                send(connection, archive, half: true, open: true)
                state.withLock { $0.held.append(connection) }
            case .gone: send(connection, nil)
            }
        }
    }

    /// Sends the body, or 404 without one. The header always says how long the
    /// whole body is.
    private func send(
        _ connection: NWConnection, _ body: Data?, half: Bool = false, open: Bool = false
    ) {
        let whole = body ?? Data()
        let header =
            "HTTP/1.1 \(body == nil ? "404 Not Found" : "200 OK")\r\n"
            + "Content-Length: \(whole.count)\r\nConnection: close\r\n\r\n"
        let sent = half ? whole.prefix(whole.count / 2) : whole
        connection.send(
            content: Data(header.utf8) + sent,
            completion: .contentProcessed { _ in
                if !open { connection.cancel() }
            })
    }
}
