import FernbackKit
import SwiftUI

struct SearchResults: View {
    @Environment(AppModel.self) private var model

    private var browser: BrowserModel { model.browser }

    var body: some View {
        FileTable(entries: browser.isPreparing ? [] : browser.results ?? [], showsFolders: true)
            .overlay {
                if browser.isPreparing {
                    PreparingView()
                } else if let problem = browser.problem {
                    ContentUnavailableView(
                        "Can’t Search", systemImage: "exclamationmark.triangle", description: Text(problem)
                    )
                } else if browser.results?.isEmpty == true {
                    ContentUnavailableView.search(text: browser.searchText)
                }
            }
            .navigationTitle("Search")
            .navigationSubtitle(browser.results.map { "^[\($0.count) result](inflect: true)" } ?? "")
    }
}
