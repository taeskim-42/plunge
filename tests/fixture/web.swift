import AppKit
import WebKit
final class Away: NSWindow {
  override func constrainFrameRect(_ r: NSRect, to s: NSScreen?) -> NSRect { r }
  override var canBecomeKey: Bool { true }
}
final class D: NSObject, NSApplicationDelegate, WKScriptMessageHandler, WKNavigationDelegate {
  var window: NSWindow!
  func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) { print("page", m.body); fflush(stdout) }
  func webView(_ w: WKWebView, didFinish n: WKNavigation!) { print("up"); fflush(stdout) }
  func applicationDidFinishLaunching(_ n: Notification) {
    window = Away(contentRect: NSRect(x: -9000, y: -9000, width: 1100, height: 1600), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "shop"
    let conf = WKWebViewConfiguration(); conf.userContentController.add(self, name: "log")
    let w = WKWebView(frame: NSRect(x: 0, y: 0, width: 1100, height: 1600), configuration: conf); w.navigationDelegate = self
    window.contentView!.addSubview(w); w.loadFileURL(URL(fileURLWithPath: CommandLine.arguments[1]), allowingReadAccessTo: URL(fileURLWithPath: "/"))
    window.setFrameOrigin(NSPoint(x: -9000, y: -9000)); window.alphaValue = 0; window.ignoresMouseEvents = true; window.hasShadow = false; window.orderBack(nil)
  }
}
let app = NSApplication.shared; app.setActivationPolicy(.accessory); let d = D(); app.delegate = d
DispatchQueue.main.asyncAfter(deadline: .now() + 500) { exit(0) }
app.run()
