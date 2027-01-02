import Foundation

/// Ana's made-up files, with a believable past.
public struct DemoFile: Sendable {
    /// When it was saved, in hours before now, and how big it was.
    struct Version: Sendable {
        var hoursAgo: Double
        var size: Int64
    }

    var path: String
    var versions: [Version]
    var deletedHoursAgo: Double?

    init(_ path: String, _ versions: [(Double, Int64)], deleted: Double? = nil) {
        self.path = "/Users/ana/" + path
        self.versions = versions.map { Version(hoursAgo: $0.0, size: $0.1) }
        deletedHoursAgo = deleted
    }

    public static let sources = ["/Users/ana/Documents", "/Users/ana/Pictures", "/Users/ana/Projects"]

    static let all: [DemoFile] = [
        DemoFile("Documents/Budget 2026.csv", [
            (3100, 4_812), (1500, 9_204), (700, 11_310), (170, 12_044), (49, 12_690), (26, 13_118), (3.4, 13_402),
        ]),
        DemoFile("Documents/Garden plan.txt", [
            (2400, 1_920), (1300, 2_866), (640, 3_410), (220, 5_102), (49, 5_377), (26, 6_240), (3.4, 6_518),
        ]),
        DemoFile("Documents/Reading list.txt", [(2900, 640), (1200, 1_180), (75, 1_422)]),
        DemoFile("Documents/Sourdough notes.txt", [(2000, 2_210), (400, 3_050)], deleted: 60),
        DemoFile("Documents/Lease agreement.pdf", [(3300, 482_113)]),
        DemoFile("Documents/Travel insurance.pdf", [(1800, 311_020)]),
        DemoFile("Documents/Thesis/Chapter 1.md", [(3000, 21_402), (1400, 38_216), (320, 41_009)]),
        DemoFile("Documents/Thesis/Chapter 2.md", [(1300, 12_877), (310, 33_560), (28, 36_912)]),
        DemoFile("Documents/Thesis/Chapter 3.md", [(330, 4_100), (52, 14_283), (27, 17_760), (5.2, 19_034), (1.3, 19_871)]),
        DemoFile("Documents/Thesis/Chapter 3 old draft.md", [(500, 9_214)], deleted: 28),
        DemoFile("Documents/Thesis/References.bib", [(2800, 8_330), (800, 15_911), (100, 18_204)]),
        DemoFile("Documents/Letters/Cover letter.txt", [(2600, 2_640), (640, 2_904)]),
        DemoFile("Documents/Letters/Thank you, Grandma.txt", [(150, 1_044)]),
        DemoFile("Pictures/Iceland/Black beach.png", [(2100, 6_204_118)]),
        DemoFile("Pictures/Iceland/Northern lights.png", [(2100, 7_481_006)]),
        DemoFile("Pictures/Iceland/Waterfall.png", [(2100, 5_930_442)]),
        DemoFile("Pictures/Garden in June.png", [(1000, 4_118_930)]),
        DemoFile("Pictures/New puppy.png", [(200, 3_902_557)]),
        DemoFile("Projects/Weather station/README.md", [(1700, 1_204), (90, 2_318)]),
        DemoFile("Projects/Weather station/station.py", [(1700, 3_880), (420, 7_022), (90, 8_145), (4.2, 8_390)]),
        DemoFile("Projects/Weather station/readings.csv", [(1650, 20_480), (600, 88_064), (45, 131_072), (2.2, 134_220)]),
        DemoFile("Projects/Portfolio/index.html", [(1100, 6_144), (260, 9_830)]),
        DemoFile("Projects/Portfolio/style.css", [(1100, 2_048), (260, 4_212)]),
    ]

    /// Sample text to restore, so previews show something.
    static func contents(of path: String, saved: Date) -> String {
        let name = (path as NSString).lastPathComponent
        let date = saved.formatted(date: .long, time: .shortened)
        return switch (path as NSString).pathExtension {
        case "csv": "Month,Rent,Food,Savings\nOctober,900,310,250\nNovember,900,284,300\nDecember,900,402,150\n"
        case "md": "# \((name as NSString).deletingPathExtension)\n\nSample text from Fernback’s demo, saved \(date).\n"
        default: "\(name)\n\nSample text from Fernback’s demo, saved \(date).\n"
        }
    }
}
