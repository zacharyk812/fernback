import CoreTransferable
import FernbackKit

/// A file dragged out of a backup. It's only restored when it's dropped.
struct DraggedEntry: Transferable {
    var entry: Entry
    var restorer: Restorer

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(exportedContentType: .data) { dragged in
            SentTransferredFile(try await dragged.restorer.temporaryCopy(of: dragged.entry))
        }
        .suggestedFileName { $0.entry.name }
    }
}
