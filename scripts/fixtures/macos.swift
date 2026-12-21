import AppKit

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let root = Bundle.main.bundleURL.deletingLastPathComponent()
func marker(_ name: String) -> URL { root.appendingPathComponent(name) }
func exists(_ name: String) -> Bool { FileManager.default.fileExists(atPath: marker(name).path) }
func mark(_ name: String, _ value: String = "1") {
    try! value.write(to: marker(name), atomically: true, encoding: .utf8)
}
mark("starts", ((try? String(contentsOf: marker("starts"), encoding: .utf8)) ?? "") + "1")
let windows = [60, 440].map { x in
    NSWindow(contentRect: NSRect(x: CGFloat(x), y: 100, width: 320, height: 180),
             styleMask: [.titled, .closable, .resizable, .miniaturizable], backing: .buffered, defer: false)
}
let first = windows[0]
first.title = "Detection fixture"
first.orderFrontRegardless()
let original = first.frame
var moved = false
func moveFixture() {
    windows[1].isReleasedWhenClosed = false
    windows[1].close()
    first.setFrame(NSRect(x: 220, y: 165, width: 420, height: 290), display: true)
    moved = first.frame.origin != original.origin && first.frame.size != original.size
    if moved { mark("moved") }
}
if exists("move") { moveFixture() } else { windows[1].orderFrontRegardless() }
DispatchQueue.main.async {
    mark("ready")
    fflush(stdout)
}
Timer.scheduledTimer(withTimeInterval: 0.06, repeats: true) { _ in
    if exists("quit") { app.terminate(nil) }
    if !moved && exists("move") { moveFixture() }
    if moved && exists("check") {
        mark("verified", first.frame == original ? "yes" : "no")
        app.terminate(nil)
    }
}
app.run()
