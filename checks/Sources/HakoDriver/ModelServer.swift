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
    private let failure = Mutex<String?>(nil)

    private let pause: Double

    public init(saying answer: String, uses: [Use] = [], pause: Double = 0) throws {
        self.answer = answer
        self.uses = uses
        self.pause = pause
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
        listener = try NWListener(using: parameters)
    }

    public var address: String {
        "http://127.0.0.1:\(listener.port?.rawValue ?? 0)"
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
        let isQuestion = request.line.hasPrefix("POST /v1/messages?")
        let isBusy = request.body.contains("\"text\":\"混んでいる")
        let text =
            isQuestion && isBusy
            ? "HTTP/1.1 529 Overloaded\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            : isQuestion
                ? "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n"
                    + events(for: request.body)
                : "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        queue.asyncAfter(deadline: .now() + (isQuestion ? pause : 0)) {
            connection.send(
                content: Data(text.utf8), completion: .contentProcessed { _ in connection.cancel() }
            )
        }
    }

    private func events(for body: String) -> String {
        // The questions that Claude Code asks for itself have no tools.
        let use = uses.enumerated().first { number, use in
            body.contains(#""tools":[{"#) && body.contains(use.when)
                && !body.contains("toolu_use\(number)")
        }
        let block: String
        let delta: String
        if let (number, use) = use {
            block =
                #"{"type":"tool_use","id":"toolu_use\#(number)","name":"\#(use.tool)","input":{}}"#
            delta =
                #"{"type":"input_json_delta","partial_json":\#(quoted(use.input.contains("PLANFILE") ? use.input.replacing("PLANFILE", with: plan(in: body)) : use.input))}"#
        } else {
            block = #"{"type":"text","text":""}"#
            delta = #"{"type":"text_delta","text":\#(quoted(answer))}"#
        }
        let reason = use == nil ? "end_turn" : "tool_use"
        let usage = #""usage":{"input_tokens":1,"output_tokens":1}"#
        return [
            #"{"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","#
                + #""model":"claude","content":[],"stop_reason":null,"stop_sequence":null,\#(usage)}}"#,
            #"{"type":"content_block_start","index":0,"content_block":\#(block)}"#,
            #"{"type":"content_block_delta","index":0,"delta":\#(delta)}"#,
            #"{"type":"content_block_stop","index":0}"#,
            #"{"type":"message_delta","delta":{"stop_reason":"\#(reason)","stop_sequence":null},"#
                + #"\#(usage)}"#,
            #"{"type":"message_stop"}"#,
        ].map { event in
            let name = event.split(separator: "\"")[3]
            return "event: \(name)\ndata: \(event)\n\n"
        }.joined()
    }

    /// The file that Claude Code has the plan written into.
    private func plan(in body: String) -> String {
        guard let folder = body.range(of: "/.claude/plans/", options: .backwards) else {
            return "/none"
        }
        let isPath = { (char: Character) in
            char.isASCII && (char.isLetter || char.isNumber || "/._-".contains(char))
        }
        let before = body[..<folder.lowerBound].reversed().prefix(while: isPath).reversed()
        let after = body[folder.lowerBound...].prefix(while: isPath)
        return String(before) + after
    }

    private func quoted(_ text: String) -> String {
        String(decoding: (try? JSONEncoder().encode(text)) ?? Data(), as: UTF8.self)
    }
}
