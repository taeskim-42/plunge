import AppKit
final class Away: NSWindow {
  override func constrainFrameRect(_ r: NSRect, to s: NSScreen?) -> NSRect { r }
  override var canBecomeKey: Bool { true }
}
final class D: NSObject, NSApplicationDelegate, NSTableViewDataSource, NSTableViewDelegate, NSTextViewDelegate, NSTextFieldDelegate, NSSearchFieldDelegate {
  var window: NSWindow!
  var changes: DispatchSourceSignal!
  @objc func sent() { say("sent") }
  func say(_ s: String) { print(s, NSApp.isActive ? "ACTIVE" : "back"); fflush(stdout) }
  @objc func did(_ c: NSControl) {
    let n = c.accessibilityLabel() ?? "?"
    switch c {
    case let p as NSPopUpButton: say("\(n) = \(p.titleOfSelectedItem ?? "-")")
    case let s as NSSegmentedControl: say("\(n) = \(s.selectedSegment)")
    case let b as NSButton: say("\(n) = \(b.state.rawValue)")
    default: say("\(n) = \(c.stringValue)")
    }
  }
  func numberOfRows(in t: NSTableView) -> Int { 3 }
  func tableView(_ t: NSTableView, objectValueFor c: NSTableColumn?, row: Int) -> Any? { ["Alpha note", "Beta note", "Gamma note"][row] }
  func tableViewSelectionDidChange(_ n: Notification) { say("row = \((n.object as! NSTableView).selectedRow)") }
  func textDidChange(_ n: Notification) { say("body changed = \((n.object as! NSTextView).string)") }
  func controlTextDidChange(_ n: Notification) { say("field changed = \((n.object as! NSControl).stringValue)") }
  func applicationDidFinishLaunching(_ n: Notification) {
    window = Away(contentRect: NSRect(x: -6000, y: -6000, width: 500, height: 700), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "controls"
    let v = window.contentView!; var y: CGFloat = 10
    func put(_ c: NSView, _ name: String, _ h: CGFloat = 26) { c.frame = NSRect(x: 10, y: y, width: 300, height: h); c.setAccessibilityLabel(name); if let k = c as? NSControl { k.target = self; k.action = #selector(did(_:)) }; v.addSubview(c); y += h + 8 }
    let f = NSTextField(string: ""); f.delegate = self; put(f, "Title")
    let s = NSSearchField(); s.delegate = self; put(s, "Search notes")
    put(NSSecureTextField(string: ""), "Secret")
    let b = NSButton(title: "New Note", target: nil, action: nil); put(b, "New Note")
    let c = NSButton(checkboxWithTitle: "Pinned", target: nil, action: nil); put(c, "Pinned")
    let p = NSPopUpButton(); p.addItems(withTitles: ["Small", "Medium", "Large"]); put(p, "Size")
    let g = NSSegmentedControl(labels: ["List", "Gallery"], trackingMode: .selectOne, target: nil, action: nil); put(g, "View")
    let l = NSSlider(value: 3, minValue: 0, maxValue: 10, target: nil, action: nil); put(l, "Volume")
    let d = NSDatePicker(); d.datePickerElements = .yearMonthDay; put(d, "Due")
    let m = NSComboBox(); m.addItems(withObjectValues: ["Work", "Home"]); put(m, "Folder")
    let st = NSStepper(); put(st, "Copies")
    let sw = NSSwitch(); put(sw, "Sync")
    let t = NSTableView(); t.addTableColumn(NSTableColumn(identifier: .init("a"))); t.dataSource = self; t.delegate = self; let sc = NSScrollView(); sc.documentView = t; put(sc, "Notes list", 80)
    let x = NSTextView(frame: NSRect(x: 0, y: 0, width: 300, height: 100)); x.delegate = self; let sx = NSScrollView(); sx.documentView = x; put(sx, "Body", 100); x.setAccessibilityLabel("Body")
    let file = NSMenu(title: "File"); let send = NSMenuItem(title: "Send", action: #selector(sent), keyEquivalent: ""); send.target = self; file.addItem(send)
    let bar = NSMenu(); for m in [NSMenu(title: "Controls"), file] { let i = NSMenuItem(); i.submenu = m; bar.addItem(i) }; NSApp.mainMenu = bar
    signal(SIGUSR1, SIG_IGN); changes = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main); changes.setEventHandler { f.stringValue = "changed by somebody" }; changes.resume()
    window.setFrameOrigin(NSPoint(x: -6000, y: -6000)); window.alphaValue = 0; window.ignoresMouseEvents = true; window.hasShadow = false; window.orderBack(nil)
    print("up", window.frame); fflush(stdout)
  }
}
let app = NSApplication.shared; app.setActivationPolicy(.accessory); let d = D(); app.delegate = d
DispatchQueue.main.asyncAfter(deadline: .now() + 120) { exit(0) }
app.run()
