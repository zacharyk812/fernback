import FernbackKit
import Foundation
import Testing
@testable import Fernback

struct BrowserModelTests {
    let browser = BrowserModel(client: DemoClient())
    let documents = "/Users/ana/Documents"

    private func load() async {
        browser.roots = DemoFile.sources
        browser.open(documents)
        await browser.loadSnapshots()
        await browser.loadFolder()
    }

    @Test func remembersWhereYouWere() async {
        await load()
        #expect(!browser.canGoUp)
        browser.open(documents + "/Thesis")
        #expect(browser.trail == [documents, documents + "/Thesis"])
        browser.goBack()
        #expect(browser.folder == documents)
        browser.goForward()
        browser.goUp()
        #expect(browser.folder == documents)
        #expect(browser.selection == [documents + "/Thesis"])
        #expect(!browser.canGoForward)
    }

    @Test func movesThroughTime() async throws {
        await load()
        #expect(browser.isLatest && !browser.canStep(1))
        browser.step(-1)
        #expect(!browser.isLatest)
        browser.step(1)
        #expect(browser.isLatest)

        browser.snapshotID = browser.snapshots.first?.id
        await browser.loadFolder()
        #expect(!browser.entries.contains { $0.name == "Garden plan.txt" })
        #expect(!browser.canStep(-1))
    }

    @Test func forgetsABackupThatWasCleanedUp() async {
        browser.snapshotID = "gone"
        await browser.loadSnapshots()
        #expect(browser.isLatest)
    }

    @Test func showsVersionsAndWhenTheyChanged() async {
        await load()
        browser.selection = [documents + "/Garden plan.txt"]
        await browser.loadVersions()
        #expect(browser.versions.count == 7)
        #expect(browser.changedSnapshotIDs.count == 7)
        #expect(browser.versions.first?.isCurrent == true)
    }

    @Test func searchFindsDeletedFiles() async {
        await load()
        browser.searchText = " sourdough "
        await browser.search()
        #expect(browser.shown.map(\.name) == ["Sourdough notes.txt"])
        browser.searchText = ""
        await browser.search()
        #expect(browser.shown == browser.entries)
    }

    @Test func opensADeletedFileWhereItLastExisted() async throws {
        let model = AppModel(mode: .demo(.healthy))
        model.browser.roots = DemoFile.sources
        await model.browser.loadSnapshots()
        model.browser.searchText = "sourdough"
        await model.browser.search()
        model.open(try #require(model.browser.shown.first))
        await model.browser.loadFolder()
        #expect(model.section == .folder(documents))
        #expect(model.browser.selectedVersions.map(\.name) == ["Sourdough notes.txt"])
    }
}
