//
//  LogTests.swift
//  GoxVietTests
//
//  Unit tests for Log.readTail
//

import XCTest
@testable import goxviet

@MainActor
final class LogTests: XCTestCase {
    private var url: URL!

    override func setUpWithError() throws {
        try super.setUpWithError()
        url = FileManager.default.temporaryDirectory
            .appendingPathComponent("goxviet-logtail-\(UUID().uuidString).log")
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: url)
        try super.tearDownWithError()
    }

    private func write(_ text: String) throws {
        try text.write(to: url, atomically: true, encoding: .utf8)
    }

    func testReadTailReturnsAllLinesWhenFewerThanMax() throws {
        try write("one\ntwo\nthree\n")
        XCTAssertEqual(Log.readTail(maxLines: 10, from: url), "one\ntwo\nthree")
    }

    func testReadTailTruncatesToLastLines() throws {
        try write((1...5).map { "line\($0)" }.joined(separator: "\n") + "\n")
        XCTAssertEqual(Log.readTail(maxLines: 2, from: url), "line4\nline5")
    }

    func testReadTailMissingFileIsEmpty() {
        XCTAssertEqual(Log.readTail(maxLines: 10, from: url), "")
    }

    func testFileURLPointsAtKeyboardLog() {
        XCTAssertEqual(Log.fileURL.lastPathComponent, "keyboard.log")
        XCTAssertTrue(Log.fileURL.path.contains("Logs/GoxViet"))
    }
}
