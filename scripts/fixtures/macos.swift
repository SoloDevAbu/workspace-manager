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
// Advertise the complete standard-window state surface to Accessibility.
first.collectionBehavior = [.fullScreenPrimary]
first.isRestorable = false
first.title = "Detection fixture"
first.orderFrontRegardless()
// Independent AppKit signals for diagnosing AX state propagation on hosted Macs.
let notifications = NotificationCenter.default
let minimized = notifications.addObserver(forName: NSWindow.didMiniaturizeNotification,
                                         object: first, queue: .main) { _ in mark("mini") }
let expanded = notifications.addObserver(forName: NSWindow.didDeminiaturizeNotification,
                                        object: first, queue: .main) { _ in mark("unmini") }
// Compare every relaunch to the actual pre-move frame of the captured
// window, independent of any fresh AppKit placement in a new process.
var original = first.frame
let baseline = marker("original-frame")
var moved = false
func moveFixture() {
    if exists("original-frame") {
        original = try! JSONDecoder().decode(CGRect.self, from: Data(contentsOf: baseline))
    } else {
        original = first.frame
        try! JSONEncoder().encode(original).write(to: baseline, options: .atomic)
    }
    if exists("edited") {
        original.origin.x += 32
        original.size.width += 24
    }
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
        let actual = first.frame
        // Only report absolute deviations of this hard-coded fixture.
        let errors = [actual.minX - original.minX, actual.minY - original.minY,
                      actual.width - original.width, actual.height - original.height]
        mark("verified", actual == original ? "yes" : "fixture differences " + errors.map { String(Double(abs($0))) }.joined(separator: ","))
        app.terminate(nil)
    }
}
app.run()
