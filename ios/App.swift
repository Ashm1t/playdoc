import UIKit
import WebKit
import AVFoundation

/// The iPhone shell: the same jobs MainActivity does on Android, around the same deck page.
@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(_ application: UIApplication,
                     didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        application.isIdleTimerDisabled = true
        allowKeyboardWithoutTap()
        window = UIWindow(frame: UIScreen.main.bounds)
        window?.rootViewController = DeckController()
        window?.makeKeyAndVisible()
        return true
    }

    func application(_ application: UIApplication,
                     supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        .allButUpsideDown
    }
}

/// iOS only raises the keyboard for a focus() that follows a tap. The deck also focuses when the
/// computer reports a text box, so that rule is switched off. This relies on a private WebKit
/// method: fine for a sideloaded app, not acceptable to the App Store.
private func allowKeyboardWithoutTap() {
    let name = "_elementDidFocus:userIsInteracting:blurPreviousNode:activityStateChanges:userObject:"
    let selector = sel_getUid(name)
    guard let content = NSClassFromString("WKContentView"),
          let method = class_getInstanceMethod(content, selector) else { return }
    typealias Original = @convention(c) (AnyObject, Selector, UnsafeRawPointer, Bool, Bool, Bool, AnyObject?) -> Void
    let original = unsafeBitCast(method_getImplementation(method), to: Original.self)
    let replacement: @convention(block) (AnyObject, UnsafeRawPointer, Bool, Bool, Bool, AnyObject?) -> Void = {
        view, info, _, blur, changes, object in
        original(view, selector, info, true, blur, changes, object)
    }
    method_setImplementation(method, imp_implementationWithBlock(replacement))
}

final class DeckController: UIViewController, WKUIDelegate, WKNavigationDelegate {
    private var web: WKWebView!
    private var typing = false
    private var mask: UIInterfaceOrientationMask = .landscape

    /// The page calls window.Android.*. A prompt() is the one call into native code that can
    /// return a value straight away, so every function goes through it.
    private let shim = """
    (() => {
      const call = (name, ...args) => prompt('playdoc:' + name, JSON.stringify(args)) || '';
      window.Android = {};
      for (const name of ['getScreen','getConfig','saveConfig','setTyping','getClipboard',
                          'setClipboard','toast','scan','openClaude'])
        window.Android[name] = (...args) => call(name, ...args);
    })();
    """

    override var supportedInterfaceOrientations: UIInterfaceOrientationMask { mask }
    override var prefersStatusBarHidden: Bool { true }
    override var prefersHomeIndicatorAutoHidden: Bool { true }
    override var preferredScreenEdgesDeferringSystemGestures: UIRectEdge { .all }

    override func viewDidLoad() {
        super.viewDidLoad()
        let dark = UIColor(red: 7/255, green: 2/255, blue: 3/255, alpha: 1)
        view.backgroundColor = dark

        let config = WKWebViewConfiguration()
        config.userContentController.addUserScript(
            WKUserScript(source: shim, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        web = WKWebView(frame: .zero, configuration: config)
        web.uiDelegate = self
        web.navigationDelegate = self
        web.isOpaque = false
        web.backgroundColor = dark
        web.scrollView.isScrollEnabled = false
        web.scrollView.contentInsetAdjustmentBehavior = .never
        web.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(web)
        view.keyboardLayoutGuide.usesBottomSafeArea = false
        NSLayoutConstraint.activate([
            web.topAnchor.constraint(equalTo: view.topAnchor),
            web.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            web.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            web.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor),
        ])

        NotificationCenter.default.addObserver(self, selector: #selector(keyboardHidden),
                                               name: UIResponder.keyboardDidHideNotification, object: nil)
        // The page loads its styles and scripts from the same folder, so that folder is readable, and nothing else.
        let page = Bundle.main.url(forResource: "index", withExtension: "html", subdirectory: "web")!
        web.loadFileURL(page, allowingReadAccessTo: page.deletingLastPathComponent())
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        web.evaluateJavaScript("window.layout && layout()")
    }

    /// Turning the phone end for end moves the camera to the other side without changing the size.
    override func viewSafeAreaInsetsDidChange() {
        super.viewSafeAreaInsetsDidChange()
        web?.evaluateJavaScript("window.layout && layout()")
    }

    @objc private func keyboardHidden() {
        if typing { web.evaluateJavaScript("closeKeys()") }
    }

    /// Never leave the bundled page: it can reach native functions.
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        decisionHandler(action.request.url?.isFileURL == true ? .allow : .cancel)
    }

    func webView(_ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String,
                 defaultText: String?, initiatedByFrame frame: WKFrameInfo,
                 completionHandler: @escaping (String?) -> Void) {
        guard prompt.hasPrefix("playdoc:") else { return completionHandler(nil) }
        let args = (try? JSONSerialization.jsonObject(with: Data((defaultText ?? "[]").utf8))) as? [Any] ?? []
        let first = args.first as? String ?? ""
        var answer = ""
        switch String(prompt.dropFirst("playdoc:".count)) {
        case "getScreen": answer = describeScreen()
        case "getConfig":
            let saved = UserDefaults.standard
            answer = json([saved.string(forKey: "host") ?? "", saved.string(forKey: "token") ?? ""])
        case "saveConfig" where args.count == 2:
            UserDefaults.standard.set(first, forKey: "host")
            UserDefaults.standard.set(args[1] as? String ?? "", forKey: "token")
        case "setTyping":
            let on = args.first as? Bool ?? false
            DispatchQueue.main.async { self.setTyping(on) }
        case "getClipboard": answer = UIPasteboard.general.string ?? ""
        case "setClipboard": UIPasteboard.general.string = first
        case "toast": toast(first)
        case "scan": DispatchQueue.main.async { self.scan() }
        case "openClaude": DispatchQueue.main.async { self.openClaude() }
        default: break
        }
        completionHandler(answer)
    }

    private func json(_ value: Any) -> String {
        guard let data = try? JSONSerialization.data(withJSONObject: value) else { return "" }
        return String(decoding: data, as: UTF8.self)
    }

    /// iOS reports safe areas, not the camera's outline, so the outline is estimated from them.
    private func describeScreen() -> String {
        let safe = view.window?.safeAreaInsets ?? .zero
        let size = view.bounds.size
        let depth = max(safe.top, safe.left, safe.right)
        var holes: [[CGFloat]] = []
        if depth > 40 {   // notch or Dynamic Island
            let thick: CGFloat = depth > 52 ? 48 : 34
            let long: CGFloat = depth > 52 ? 126 : 170
            switch view.window?.windowScene?.interfaceOrientation {
            case .landscapeRight: holes = [[0, (size.height - long) / 2, thick, (size.height + long) / 2]]
            case .landscapeLeft: holes = [[size.width - thick, (size.height - long) / 2, size.width, (size.height + long) / 2]]
            default: holes = [[(size.width - long) / 2, 0, (size.width + long) / 2, thick]]
            }
        }
        return json(["radius": depth > 40 ? 44 : 0, "holes": holes] as [String: Any])
    }

    private func setTyping(_ on: Bool) {
        typing = false   // hiding the keyboard while turning must not count as the user closing it
        turn(on ? .portrait : .landscape)
        if on {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                self.web.evaluateJavaScript("ta.blur(); ta.focus()") { _, _ in self.typing = true }
            }
        } else {
            view.endEditing(true)
        }
    }

    private func turn(_ next: UIInterfaceOrientationMask) {
        mask = next
        setNeedsUpdateOfSupportedInterfaceOrientations()
        view.window?.windowScene?.requestGeometryUpdate(.iOS(interfaceOrientations: next))
    }

    private func scan() {
        let scanner = Scanner()
        scanner.found = { [weak self] code in self?.paired(code) }
        scanner.modalPresentationStyle = .fullScreen
        present(scanner, animated: true)
    }

    /// Accepts the bridge's code: playdoc://pair?h=ADDRESS&t=CODE
    private func paired(_ scanned: String) {
        let link = URLComponents(string: scanned)
        let value = { (key: String) in link?.queryItems?.first { $0.name == key }?.value }
        guard link?.scheme == "playdoc", let host = value("h"), let token = value("t") else {
            return toast("That is not a Playdoc code")
        }
        web.evaluateJavaScript("pair(...\(json([host, token])))")
    }

    private func openClaude() {
        UIApplication.shared.open(URL(string: "claude://")!) { opened in
            if !opened { self.toast("Install the Claude app to continue the session on this phone") }
        }
    }

    private func toast(_ message: String) {
        let label = UILabel()
        label.text = "  \(message)  "
        label.textColor = .white
        label.backgroundColor = UIColor(white: 0.12, alpha: 0.95)
        label.font = .systemFont(ofSize: 14)
        label.layer.cornerRadius = 10
        label.clipsToBounds = true
        label.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(label)
        NSLayoutConstraint.activate([
            label.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            label.bottomAnchor.constraint(equalTo: web.bottomAnchor, constant: -60),
            label.heightAnchor.constraint(equalToConstant: 36),
            label.widthAnchor.constraint(lessThanOrEqualTo: view.widthAnchor, constant: -24),
        ])
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.2) { label.removeFromSuperview() }
    }
}

final class Scanner: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    var found: ((String) -> Void)?
    private let session = AVCaptureSession()
    private var preview: AVCaptureVideoPreviewLayer!

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        preview = AVCaptureVideoPreviewLayer(session: session)
        preview.videoGravity = .resizeAspectFill
        view.layer.addSublayer(preview)

        let close = UIButton(type: .system, primaryAction: UIAction(title: "Close") { [weak self] _ in
            self?.dismiss(animated: true)
        })
        close.tintColor = .white
        close.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(close)
        NSLayoutConstraint.activate([
            close.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 12),
            close.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -20),
        ])

        AVCaptureDevice.requestAccess(for: .video) { [weak self] allowed in
            if allowed { DispatchQueue.global(qos: .userInitiated).async { self?.start() } }
        }
    }

    private func start() {
        guard let camera = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: camera), session.canAddInput(input) else { return }
        session.addInput(input)
        let output = AVCaptureMetadataOutput()
        guard session.canAddOutput(output) else { return }
        session.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: .main)
        output.metadataObjectTypes = [.qr]
        session.startRunning()
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        preview.frame = view.bounds
        guard let link = preview.connection, link.isVideoOrientationSupported else { return }
        switch view.window?.windowScene?.interfaceOrientation {
        case .landscapeLeft: link.videoOrientation = .landscapeLeft
        case .landscapeRight: link.videoOrientation = .landscapeRight
        default: link.videoOrientation = .portrait
        }
    }

    func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject],
                        from connection: AVCaptureConnection) {
        guard let code = (objects.first as? AVMetadataMachineReadableCodeObject)?.stringValue,
              session.isRunning else { return }
        session.stopRunning()
        dismiss(animated: true) { self.found?(code) }
    }
}
