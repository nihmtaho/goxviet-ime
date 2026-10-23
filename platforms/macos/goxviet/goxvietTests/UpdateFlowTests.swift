import XCTest
@testable import goxviet

@MainActor
final class UpdateFlowTests: XCTestCase {
    private var suiteNames: [String] = []
    private var dmgURLs: [URL] = []

    override func tearDown() {
        for name in suiteNames {
            UserDefaults().removePersistentDomain(forName: name)
        }
        for url in dmgURLs {
            try? FileManager.default.removeItem(at: url)
        }
        suiteNames.removeAll()
        dmgURLs.removeAll()
        super.tearDown()
    }

    private func makeSuite() -> (manager: UpdateManager, defaults: UserDefaults, dmgURL: URL) {
        let name = "UpdateFlowTests-\(UUID().uuidString)"
        suiteNames.append(name)
        let defaults = UserDefaults(suiteName: name)!
        let dmgURL = FileManager.default.temporaryDirectory
            .appendingPathComponent("GoxViet-test-\(UUID().uuidString).dmg")
        FileManager.default.createFile(atPath: dmgURL.path, contents: Data())
        dmgURLs.append(dmgURL)
        return (UpdateManager(defaults: defaults), defaults, dmgURL)
    }

    func testInstallIsIgnoredWhenNothingIsReady() {
        let manager = UpdateManager.shared
        manager.installPendingUpdate()   // state == .idle
        if case .installing = manager.state {
            XCTFail("must not install without a ready-to-install update")
        }
    }

    func testSecondInstallCallWhileInstallingIsNoOp() {
        let (manager, _, _) = makeSuite()
        manager.simulateState(.installing)
        manager.installPendingUpdate()
        guard case .installing = manager.state else {
            return XCTFail("state must stay .installing on a second install call")
        }
    }

    func testBackgroundCheckDoesNotClobberReadyToInstall() {
        let (manager, _, _) = makeSuite()
        manager.simulateState(.readyToInstall)

        manager.checkForUpdatesSilently()

        guard case .readyToInstall = manager.state else {
            return XCTFail("a background check must not erase a waiting update")
        }
    }

    func testPendingUpdatePersistsAndRestores() {
        let (manager, defaults, dmgURL) = makeSuite()
        let info = UpdateInfo(
            version: "999.0.0",
            downloadURL: dmgURL,
            releaseNotes: "Release notes",
            publishedAt: nil
        )
        manager.persistPendingUpdate(info, at: dmgURL)

        let restored = UpdateManager(defaults: defaults)
        restored.start()

        guard case .readyToInstall = restored.state else {
            return XCTFail("persisted update should restore as .readyToInstall")
        }
        XCTAssertEqual(restored.pendingUpdate?.version, "999.0.0")
        XCTAssertEqual(restored.pendingUpdate?.releaseNotes, "Release notes")
    }

    func testMissingInstallerFileRestoresIdle() {
        let (_, defaults, dmgURL) = makeSuite()
        let info = UpdateInfo(
            version: "999.0.0",
            downloadURL: dmgURL,
            releaseNotes: "",
            publishedAt: nil
        )
        let manager = UpdateManager(defaults: defaults)
        manager.persistPendingUpdate(info, at: dmgURL)
        try? FileManager.default.removeItem(at: dmgURL)

        let restored = UpdateManager(defaults: defaults)
        restored.start()

        XCTAssertEqual(restored.state, .idle)
        XCTAssertNil(restored.pendingUpdate)
    }
}
