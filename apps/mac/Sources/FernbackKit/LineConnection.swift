import Foundation
import Network

/// A Unix socket that sends and receives whole lines.
actor LineConnection {
    private let connection: NWConnection
    private var buffer = Data()

    init(socket: URL) {
        connection = NWConnection(to: .unix(path: socket.path), using: .tcp)
    }

    deinit { connection.cancel() }

    nonisolated func close() { connection.cancel() }

    func open() async throws {
        let states = AsyncStream<NWConnection.State> { states in
            connection.stateUpdateHandler = { states.yield($0) }
            connection.start(queue: .global(qos: .userInitiated))
        }
        for await state in states {
            switch state {
            case .ready: return
            // A missing socket is "waiting" to Network. For us, that means no agent.
            case .waiting, .failed, .cancelled: throw AgentError.notRunning
            default: continue
            }
        }
        throw CancellationError()
    }

    func send(_ data: Data) async throws {
        try await withCheckedThrowingContinuation { (done: CheckedContinuation<Void, any Error>) in
            connection.send(content: data, completion: .contentProcessed { error in
                if error == nil { done.resume() } else { done.resume(throwing: AgentError.notRunning) }
            })
        }
    }

    func readLine() async throws -> Data {
        var searched = buffer.startIndex
        while true {
            if let end = buffer[searched...].firstIndex(of: 0x0A) {
                let line = Data(buffer[..<end])
                buffer = Data(buffer[buffer.index(after: end)...])
                return line
            }
            searched = buffer.endIndex
            buffer.append(try await receive())
        }
    }

    private func receive() async throws -> Data {
        try await withCheckedThrowingContinuation { done in
            connection.receive(minimumIncompleteLength: 1, maximumLength: 256 * 1024) { data, _, _, _ in
                if let data, !data.isEmpty {
                    done.resume(returning: data)
                } else {
                    done.resume(throwing: AgentError.notRunning)
                }
            }
        }
    }
}
