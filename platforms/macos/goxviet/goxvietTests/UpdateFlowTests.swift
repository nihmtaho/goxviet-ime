import XCTest
@testable import goxviet

@MainActor
final class UpdateFlowTests: XCTestCase {
    func testInstallIsIgnoredWhenNothingIsReady() {
        let manager = UpdateManager.shared
        manager.installPendingUpdate()   // state == .idle
        if case .installing = manager.state {
            XCTFail("must not install without a ready-to-install update")
        }
    }
}
