import AppKit

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let windows = [60, 320].map { x in
    NSWindow(contentRect: NSRect(x: CGFloat(x), y: 100, width: 220, height: 160),
             styleMask: [.titled, .closable], backing: .buffered, defer: false)
}
windows[0].title = "Detection fixture"
DispatchQueue.main.async {
    windows.forEach { $0.orderFrontRegardless() }
    print("READY")
    fflush(stdout)
}
app.run()
