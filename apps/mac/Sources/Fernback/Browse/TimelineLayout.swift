/// Two ways to move through time, until one is chosen. Only the Develop menu shows this.
enum TimelineLayout: String, CaseIterable, Identifiable {
    /// A strip of backups under the files.
    case strip
    /// A list of dates beside the files.
    case dates

    var id: Self { self }

    var title: String {
        switch self {
        case .strip: "Strip Below Files"
        case .dates: "List of Dates"
        }
    }
}
