import Foundation
import Network
import Synchronization

/// Stands in for the server of Anthropic, so that nobody has to be signed in and nothing
/// is paid for. The model says the same thing to everything, except that it first uses
/// a tool when it is told to.
public final class ModelServer: Sendable {
    /// What the model does once `when` was said, `input` being JSON.
    public struct Use: Sendable {
        let when: String
        let tool: String
        let input: String

        public init(when: String, tool: String, input: String) {
            self.when = when
            self.tool = tool
            self.input = input
        }
    }

    private let listener: NWListener
    private let queue = DispatchQueue(label: "model-server")
    private let answer: String
    private let uses: [Use]
    private let delay: Double
    private let pace: Double
    private let failure = Mutex<String?>(nil)

    /// It answers `delay` seconds after a question, as for one that the user does not
    /// wait for. With a `pace`, the answer comes in small pieces, as many seconds apart.
    public init(
        saying answer: String, uses: [Use] = [], after delay: Double = 0, pace: Double = 0
    ) throws {
        self.delay = delay
        self.pace = pace
        self.answer = answer
        self.uses = uses
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
        listener = try NWListener(using: parameters)
    }

    public var address: String {
        "http://127.0.0.1:\(listener.port?.rawValue ?? 0)"
    }

    /// What has the Claude Code of a Hako started with it ask this, where the settings of the
    /// user do not count.
    public var environment: [String: String] {
        [
            "ANTHROPIC_BASE_URL": address, "CLAUDE_CODE_OAUTH_TOKEN": "none",
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        ]
    }

    /// Starts serving, and waits until it does.
    public func start() async throws {
        listener.stateUpdateHandler = { [self] now in
            if case .failed(let error) = now { failure.withLock { $0 = "\(error)" } }
        }
        listener.newConnectionHandler = { [self] connection in
            connection.start(queue: queue)
            read(connection, Data())
        }
        listener.start(queue: queue)
        try await wait(for: "the model is served") {
            if let failure = failure.withLock({ $0 }) {
                throw CheckFailure("the model cannot be served: \(failure)")
            }
            return (listener.port?.rawValue ?? 0) != 0
        }
    }

    public func stop() {
        listener.cancel()
    }

    /// Reads a request to its end, and answers it.
    private func read(_ connection: NWConnection, _ before: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 1 << 20) {
            [self] more, _, isComplete, error in
            let read = before + (more ?? Data())
            if let request = Request(read) {
                respond(connection, request)
            } else if isComplete || error != nil {
                connection.cancel()
            } else {
                self.read(connection, read)
            }
        }
    }

    private struct Request {
        let line: Substring
        let body: String

        /// Nothing until all of it is there.
        init?(_ data: Data) {
            guard let end = data.range(of: Data("\r\n\r\n".utf8)) else { return nil }
            let lines = String(decoding: data[..<end.lowerBound], as: UTF8.self)
                .split(separator: "\r\n")
            let length = lines.lazy.compactMap { line -> Int? in
                let parts = line.split(separator: ":", maxSplits: 1)
                guard parts.first?.lowercased() == "content-length" else { return nil }
                return parts.last.flatMap { Int($0.trimmingCharacters(in: .whitespaces)) }
            }.first
            guard data.distance(from: end.upperBound, to: data.endIndex) >= length ?? 0,
                let first = lines.first
            else { return nil }
            line = first
            body = String(decoding: data[end.upperBound...], as: UTF8.self)
        }
    }

    private func respond(_ connection: NWConnection, _ request: Request) {
        guard request.line.hasPrefix("POST /v1/messages?") else {
            send(
                ["HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"],
                to: connection)
            return
        }
        let head =
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n"
        let events = events(for: request.body)
        queue.asyncAfter(deadline: .now() + delay) { [self] in
            send(pace == 0 ? [head + events.joined()] : [head] + events, to: connection)
        }
    }

    /// Sends one after the other, `pace` seconds apart.
    private func send(_ parts: [String], to connection: NWConnection) {
        guard let part = parts.first else {
            connection.cancel()
            return
        }
        connection.send(
            content: Data(part.utf8),
            completion: .contentProcessed { [self] _ in
                queue.asyncAfter(deadline: .now() + pace) { [self] in
                    send(Array(parts.dropFirst()), to: connection)
                }
            })
    }

    private func events(for body: String) -> [String] {
        // The questions that Claude Code asks for itself have no tools.
        let use = uses.enumerated().first { number, use in
            body.contains(#""tools":[{"#) && body.contains(use.when)
                && !body.contains("toolu_use\(number)")
        }
        let block: String
        let deltas: [String]
        if let (number, use) = use {
            block =
                #"{"type":"tool_use","id":"toolu_use\#(number)","name":"\#(use.tool)","input":{}}"#
            deltas = [#"{"type":"input_json_delta","partial_json":\#(quoted(use.input))}"#]
        } else {
            block = #"{"type":"text","text":""}"#
            deltas = pieces.map { #"{"type":"text_delta","text":\#(quoted($0))}"# }
        }
        let reason = use == nil ? "end_turn" : "tool_use"
        let usage = #""usage":{"input_tokens":1,"output_tokens":1}"#
        let begin = [
            #"{"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","#
                + #""model":"claude","content":[],"stop_reason":null,"stop_sequence":null,\#(usage)}}"#,
            #"{"type":"content_block_start","index":0,"content_block":\#(block)}"#,
        ]
        let end = [
            #"{"type":"content_block_stop","index":0}"#,
            #"{"type":"message_delta","delta":{"stop_reason":"\#(reason)","stop_sequence":null},"#
                + #"\#(usage)}"#,
            #"{"type":"message_stop"}"#,
        ]
        let written = deltas.map {
            #"{"type":"content_block_delta","index":0,"delta":\#($0)}"#
        }
        return (begin + written + end).map { event in
            let name = event.split(separator: "\"")[3]
            return "event: \(name)\ndata: \(event)\n\n"
        }
    }

    private var pieces: [String] {
        if pace == 0 { return [answer] }
        let letters = Array(answer)
        return stride(from: 0, to: letters.count, by: 8).map {
            String(letters[$0..<min($0 + 8, letters.count)])
        }
    }

    private func quoted(_ text: String) -> String {
        String(decoding: (try? JSONEncoder().encode(text)) ?? Data(), as: UTF8.self)
    }
}
