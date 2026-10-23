//
//  LogViewerView.swift
//  GoxViet
//
//  Live tail of the application log with Copy and Clear actions.
//

import SwiftUI
import AppKit

struct LogViewerView: View {
    private static let maxLines = 500

    /// Bumped by the section-level "Xoá log" button so the tail refreshes at once.
    var clearToken: Int = 0

    @State private var content = ""
    @State private var timer: Timer?
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text("Live Log")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundColor(.secondary)
                Spacer()
                Button {
                    copyContent()
                } label: {
                    Label(copied ? "Copied" : "Copy",
                          systemImage: copied ? "checkmark" : "doc.on.doc")
                }
                .buttonStyle(.borderless)
                .font(.system(size: 11))

                Button("Clear") {
                    Log.clear()
                    content = ""
                }
                .buttonStyle(.borderless)
                .font(.system(size: 11))
                .foregroundColor(.red)
            }

            ScrollViewReader { proxy in
                ScrollView {
                    Text(content.isEmpty ? "(no log entries)" : content)
                        .font(.system(size: 10, design: .monospaced))
                        .foregroundColor(content.isEmpty ? .secondary : .primary)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(6)
                        .id("bottom")
                }
                .background(Color(NSColor.textBackgroundColor))
                .cornerRadius(4)
                .frame(height: 150)
                .onChange(of: content) { _, _ in
                    proxy.scrollTo("bottom", anchor: .bottom)
                }
            }
        }
        .onChange(of: clearToken) { _, _ in
            reload()
        }
        .onAppear {
            reload()
            // .common keeps the timer alive while menus/tracking loops run.
            timer?.invalidate()
            let newTimer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { _ in
                reload()
            }
            RunLoop.main.add(newTimer, forMode: .common)
            timer = newTimer
        }
        .onDisappear {
            timer?.invalidate()
            timer = nil
        }
    }

    private func reload() {
        content = Log.readTail(maxLines: Self.maxLines)
    }

    private func copyContent() {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(content, forType: .string)
        copied = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { copied = false }
    }
}
