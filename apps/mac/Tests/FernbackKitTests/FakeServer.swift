import Darwin
import Foundation

/// A tiny Unix-socket server. `answer` gets each line, and returns the lines to send back.
/// Returning nil hangs up.
final class FakeServer: Sendable {
    typealias Answer = @Sendable (_ method: String, _ params: [String: Any], _ line: String) -> [String]?

    let home: URL
    private let listener: Int32

    init(answer: @escaping Answer) throws {
        // Socket paths can't be longer than 103 bytes, so stay out of the long per-user folder.
        home = URL(filePath: "/tmp/fernback-\(UUID().uuidString.prefix(8))")
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        let descriptor = socket(AF_UNIX, SOCK_STREAM, 0)
        listener = descriptor
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: home.appending(path: "agent.sock").path.utf8) }
        let bound = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                bind(descriptor, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard bound == 0, listen(descriptor, 8) == 0 else { throw POSIXError(.EADDRINUSE) }
        Thread.detachNewThread {
            while case let client = accept(descriptor, nil, nil), client >= 0 {
                Thread.detachNewThread { Self.serve(client, answer) }
            }
        }
    }

    func stop() {
        close(listener)
        try? FileManager.default.removeItem(at: home)
    }

    private static func serve(_ client: Int32, _ answer: Answer) {
        defer { close(client) }
        var on: Int32 = 1
        setsockopt(client, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        var pending = Data()
        var chunk = [UInt8](repeating: 0, count: 4096)
        while case let count = read(client, &chunk, chunk.count), count > 0 {
            pending.append(contentsOf: chunk[..<count])
            while let end = pending.firstIndex(of: 0x0A) {
                let line = Data(pending[..<end])
                pending = Data(pending[(end + 1)...])
                let request = (try? JSONSerialization.jsonObject(with: line)) as? [String: Any] ?? [:]
                let params = request["params"] as? [String: Any] ?? [:]
                guard let replies = answer(request["method"] as? String ?? "", params, String(decoding: line, as: UTF8.self))
                else { return }
                for reply in replies {
                    // Two writes, so the client also has to join split lines.
                    let bytes = Array((reply + "\n").utf8)
                    let half = bytes.count / 2
                    _ = bytes[..<half].withUnsafeBytes { write(client, $0.baseAddress, half) }
                    usleep(2000)
                    _ = bytes[half...].withUnsafeBytes { write(client, $0.baseAddress, bytes.count - half) }
                }
            }
        }
    }
}
