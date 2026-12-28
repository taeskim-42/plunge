import AppKit
final class Away: NSWindow {
  override func constrainFrameRect(_ r: NSRect, to s: NSScreen?) -> NSRect { r }
  override var canBecomeKey: Bool { true }
}
final class D: NSObject, NSApplicationDelegate {
  var window: NSWindow!
  let text = NSTextView(frame: NSRect(x: 0, y: 60, width: 300, height: 100))
  let told = NSTextField(labelWithString: "nothing yet")
  func say(_ s: String) { told.stringValue = s; print(s, "active:", NSApp.isActive); fflush(stdout) }
  @objc func newNote() { say("new note") }
  @objc func deleteNote() { say("deleted") }
  @objc func nested() { say("nested") }
  @objc func never() { say("never") }
  func applicationDidFinishLaunching(_ n: Notification) {
    let bar = NSMenu()
    func add(_ title: String, _ items: [NSMenuItem]) { let i = NSMenuItem(); let m = NSMenu(title: title); items.forEach { $0.target = $0.action == #selector(NSText.paste(_:)) ? nil : self; m.addItem($0) }; i.submenu = m; bar.addItem(i) }
    add("Hidden", [NSMenuItem(title: "Quit Hidden", action: #selector(never), keyEquivalent: "q")])
    let more = NSMenuItem(title: "More", action: nil, keyEquivalent: ""); more.submenu = NSMenu(title: "More"); let n = NSMenuItem(title: "Nested", action: #selector(nested), keyEquivalent: ""); n.target = self; more.submenu!.addItem(n)
    let off = NSMenuItem(title: "Not now", action: nil, keyEquivalent: "")
    add("File", [NSMenuItem(title: "New Note", action: #selector(newNote), keyEquivalent: "n"), NSMenuItem(title: "Delete Note…", action: #selector(deleteNote), keyEquivalent: ""), off, more])
    add("Edit", [NSMenuItem(title: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")])
    NSApp.mainMenu = bar
    window = Away(contentRect: NSRect(x: -6000, y: -6000, width: 320, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "hidden fixture"; told.frame = NSRect(x: 0, y: 0, width: 300, height: 20)
    window.contentView!.addSubview(text); window.contentView!.addSubview(told)
    window.setFrameOrigin(NSPoint(x: -6000, y: -6000)); window.alphaValue = 0; window.ignoresMouseEvents = true; window.hasShadow = false; window.orderBack(nil)
    print("up", window.frame); fflush(stdout)
  }
}
let app = NSApplication.shared; app.setActivationPolicy(.accessory); let d = D(); app.delegate = d
DispatchQueue.main.asyncAfter(deadline: .now() + 90) { exit(0) }
app.run()
