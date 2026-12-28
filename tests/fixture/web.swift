import AppKit
import WebKit
final class Away: NSWindow {
  override func constrainFrameRect(_ r: NSRect, to s: NSScreen?) -> NSRect { r }
  override var canBecomeKey: Bool { true }
}
final class D: NSObject, NSApplicationDelegate, WKScriptMessageHandler, WKNavigationDelegate {
  var window: NSWindow!
  func hide(_ w: NSWindow) { w.setFrameOrigin(NSPoint(x: -9000, y: -9000)); w.alphaValue = 0; w.ignoresMouseEvents = true; w.hasShadow = false; w.orderBack(nil) }
  func ask(_ m: String) {
    let asks = Away(contentRect: NSRect(x: -9000, y: -9000, width: 320, height: 120), styleMask: [.titled], backing: .buffered, defer: false)
    asks.title = "the page asks"; asks.isReleasedWhenClosed = false; asks.setAccessibilitySubrole(.dialog)
    let text = NSTextField(labelWithString: m); text.frame = NSRect(x: 20, y: 70, width: 280, height: 20)
    let ok = NSButton(title: "Go on", target: self, action: #selector(goOn(_:))); ok.frame = NSRect(x: 180, y: 20, width: 100, height: 30)
    asks.contentView!.addSubview(text); asks.contentView!.addSubview(ok); hide(asks); asks.makeKeyAndOrderFront(nil)
  }
  @objc func goOn(_ b: NSButton) { b.window?.close() }
  func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) { print("page", m.body); fflush(stdout); if let what = m.body as? String, what.hasPrefix("ask: ") { ask(String(what.dropFirst(5))) } }
  func webView(_ w: WKWebView, didFinish n: WKNavigation!) { print("up"); fflush(stdout) }
  func applicationDidFinishLaunching(_ n: Notification) {
    window = Away(contentRect: NSRect(x: -9000, y: -9000, width: 1100, height: 1600), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "shop"
    let conf = WKWebViewConfiguration(); conf.userContentController.add(self, name: "log")
    let w = WKWebView(frame: NSRect(x: 0, y: 0, width: 1100, height: 1600), configuration: conf); w.navigationDelegate = self
    window.contentView!.addSubview(w); w.loadFileURL(URL(fileURLWithPath: CommandLine.arguments[1]), allowingReadAccessTo: URL(fileURLWithPath: "/"))
    hide(window)
  }
}
let app = NSApplication.shared; app.setActivationPolicy(.accessory); let d = D(); app.delegate = d
DispatchQueue.main.asyncAfter(deadline: .now() + 500) { exit(0) }
app.run()
