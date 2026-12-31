import Foundation

/// One JSON-RPC 2.0 message per line.
struct Request<Params: Encodable>: Encodable {
    let jsonrpc = "2.0"
    let id = 1
    let method: String
    let params: Params?
}

struct NoParams: Encodable {}

struct SetUpParams: Encodable {
    let repo: String
    let sources: [String]
    let password: String
    let useExisting: Bool
}

struct SettingsParams: Encodable {
    let sources: [String]
    let excludes: [String]
}

struct PathParams: Encodable {
    let path: String
}

struct SearchParams: Encodable {
    let text: String
    let limit: Int
}

struct RecentParams: Encodable {
    let path: String
    let limit: Int
}

struct SizeParams: Encodable {
    let path: String
}

/// A path at some point in time. The latest one is sent as an explicit null.
struct VersionParams: Encodable {
    let path: String
    let snapshot: String?
    var target: String?

    private enum CodingKeys: CodingKey { case path, snapshot, target }

    func encode(to encoder: any Encoder) throws {
        var values = encoder.container(keyedBy: CodingKeys.self)
        try values.encode(path, forKey: .path)
        try values.encode(snapshot, forKey: .snapshot)
        try values.encodeIfPresent(target, forKey: .target)
    }
}

struct Reply<Result: Decodable>: Decodable {
    struct Failure: Decodable {
        let code: Int
        let message: String
    }

    let result: Result?
    let error: Failure?
}

struct StatusNotification: Decodable {
    let method: String
    let params: AgentStatus
}

struct Empty: Decodable {}

struct RestoredPath: Decodable {
    let path: String
}

enum Wire {
    static func encode(_ value: some Encodable) throws -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = .withoutEscapingSlashes
        return try encoder.encode(value) + [0x0A]
    }

    static func decode<Value: Decodable>(_ type: Value.Type, from line: Data) throws -> Value {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .secondsSince1970
        do {
            return try decoder.decode(type, from: line)
        } catch {
            throw AgentError.badReply
        }
    }
}
