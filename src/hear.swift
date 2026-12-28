import AVFoundation
import Foundation
import Speech
import os

public typealias Say = @convention(c) (UnsafeMutableRawPointer?, Int32, UnsafePointer<CChar>) -> Void

private enum Kind: Int32 { case partly, heard, failed, unknownLanguage, notDownloaded, noMicrophone, notAllowed, listening, gone }

private struct Listener: @unchecked Sendable {
  let say: Say
  let to: UnsafeMutableRawPointer?
  func hears(_ kind: Kind, _ text: String = "") { text.withCString { say(to, kind.rawValue, $0) } }
}

private func whyNoMicrophone() async -> Kind? {
  guard AVCaptureDevice.default(for: .audio) != nil else { return .noMicrophone }
  return await AVCaptureDevice.requestAccess(for: .audio) ? nil : .notAllowed
}

@available(macOS 26, *)
private enum Transcriber {
  case conversation(SpeechTranscriber)
  case dictation(DictationTranscriber)

  static func knowing(_ wanted: Locale) async -> Transcriber? {
    if let known = await SpeechTranscriber.supportedLocale(equivalentTo: wanted), SpeechTranscriber.isAvailable {
      return .conversation(SpeechTranscriber(locale: known, transcriptionOptions: [], reportingOptions: [.volatileResults, .fastResults], attributeOptions: []))
    }
    guard let known = await DictationTranscriber.supportedLocale(equivalentTo: wanted) else { return nil }
    return .dictation(DictationTranscriber(locale: known, contentHints: [.shortForm], transcriptionOptions: [.punctuation], reportingOptions: [.volatileResults], attributeOptions: []))
  }

  var module: any SpeechModule {
    switch self {
    case .conversation(let t): t
    case .dictation(let t): t
    }
  }

  func words(_ partly: @Sendable (String) -> Void) async throws -> String {
    var sure = ""
    func take(_ text: AttributedString, _ isFinal: Bool) {
      let now = sure + String(text.characters)
      if isFinal { sure = now }
      partly(now)
    }
    switch self {
    case .conversation(let t): for try await r in t.results { take(r.text, r.isFinal) }
    case .dictation(let t): for try await r in t.results { take(r.text, r.isFinal) }
    }
    return sure
  }
}

@available(macOS 26, *)
private func analyzer(_ module: any SpeechModule) -> SpeechAnalyzer {
  SpeechAnalyzer(modules: [module], options: .init(priority: .userInitiated, modelRetention: .lingering))
}

private final class Resampler {
  private let to: AVAudioFormat
  private var converter: AVAudioConverter?

  init(to: AVAudioFormat) { self.to = to }

  func convert(_ sound: AVAudioPCMBuffer?) -> AVAudioPCMBuffer? {
    if let sound, converter?.inputFormat != sound.format { converter = AVAudioConverter(from: sound.format, to: to) }
    guard let converter else { return nil }
    let longer = to.sampleRate / converter.inputFormat.sampleRate
    let room = AVAudioFrameCount(Double(sound?.frameLength ?? 0) * longer) + 1024
    guard let out = AVAudioPCMBuffer(pcmFormat: to, frameCapacity: room) else { return nil }
    var left = sound
    converter.convert(to: out, error: nil) { _, status in
      status.pointee = left != nil ? .haveData : sound == nil ? .endOfStream : .noDataNow
      defer { left = nil }
      return left
    }
    return out.frameLength > 0 ? out : nil
  }
}

@available(macOS 26, *)
private final class Ear: @unchecked Sendable {
  private static let arrivesWithin: TimeInterval = 0.15
  private let listener: Listener
  private let engine = AVAudioEngine()
  private let (sound, feed) = AsyncStream<AVAudioPCMBuffer>.makeStream()
  private let letGoAt = OSAllocatedUnfairLock(initialState: Double.infinity)
  private let isOver = OSAllocatedUnfairLock(initialState: false)
  private var work: Task<Void, Never>?

  init(_ locale: Locale, file: URL?, atItsSpeed: Bool, _ listener: Listener) {
    self.listener = listener
    work = Task { [self] in
      do {
        if let file { try await hear(file, atItsSpeed, locale) } else { try await hearTheMicrophone(locale) }
      } catch is CancellationError {
      } catch { listener.hears(.failed, error.localizedDescription) }
      closeMicrophone()
      listener.hears(.gone)
    }
  }

  private func hear(_ url: URL, _ atItsSpeed: Bool, _ locale: Locale) async throws {
    let file = try AVAudioFile(forReading: url)
    async let played: Void = play(file, atItsSpeed)
    try await understand(locale)
    try await played
  }

  private func hearTheMicrophone(_ locale: Locale) async throws {
    if let why = await whyNoMicrophone() { return listener.hears(why) }
    try Task.checkCancellation()
    if let whyNot = try openMicrophone() { return listener.hears(whyNot) }
    try await understand(locale)
  }

  private func openMicrophone() throws -> Kind? {
    try isOver.withLockUnchecked { isOver in
      guard !isOver, letGoAt.withLock({ $0 }) == .infinity else { return .heard }
      guard engine.inputNode.outputFormat(forBus: 0).channelCount > 0 else { return .noMicrophone }
      engine.inputNode.installTap(onBus: 0, bufferSize: 1024, format: nil) { [feed, letGoAt] sound, began in
        let heldFor = letGoAt.withLock { $0 } - AVAudioTime.seconds(forHostTime: began.hostTime)
        let held = min(Double(sound.frameLength), heldFor * sound.format.sampleRate)
        guard held >= 1 else { return }
        sound.frameLength = AVAudioFrameCount(held)
        feed.yield(sound)
      }
      try engine.start()
      return nil
    }
  }

  private func closeMicrophone() {
    isOver.withLockUnchecked { isOver in
      isOver = true
      if engine.isRunning {
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
      }
    }
    feed.finish()
  }

  private func play(_ file: AVAudioFile, _ atItsSpeed: Bool) async throws {
    defer { if !atItsSpeed { feed.finish() } }
    let step = AVAudioFrameCount(file.processingFormat.sampleRate / 10)
    while file.framePosition < file.length, let part = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: step) {
      try file.read(into: part, frameCount: step)
      if atItsSpeed { try await Task.sleep(for: .milliseconds(100)) }
      feed.yield(part)
    }
  }

  private func pass(_ format: AVAudioFormat, _ put: AsyncStream<AnalyzerInput>.Continuation) async {
    let resampler = Resampler(to: format)
    var begun = false
    for await part in sound {
      if !begun { listener.hears(.listening) }
      begun = true
      resampler.convert(part).map { _ = put.yield(AnalyzerInput(buffer: $0)) }
    }
    resampler.convert(nil).map { _ = put.yield(AnalyzerInput(buffer: $0)) }
    put.finish()
  }

  private func understand(_ locale: Locale) async throws {
    guard let transcriber = await Transcriber.knowing(locale) else { return listener.hears(.unknownLanguage, locale.identifier) }
    guard try await AssetInventory.assetInstallationRequest(supporting: [transcriber.module]) == nil,
      let format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [transcriber.module])
    else { return listener.hears(.notDownloaded, locale.identifier) }
    let (inputs, put) = AsyncStream<AnalyzerInput>.makeStream()
    let analyzer = analyzer(transcriber.module)
    async let passed: Void = pass(format, put)
    async let words = transcriber.words { [listener] in listener.hears(.partly, $0) }
    do {
      if let last = try await analyzer.analyzeSequence(inputs) { try await analyzer.finalizeAndFinish(through: last) } else { await analyzer.cancelAndFinishNow() }
      await passed
      let heard = try await words
      try Task.checkCancellation()
      listener.hears(.heard, heard)
    } catch {
      await analyzer.cancelAndFinishNow()
      throw error
    }
  }

  func finish() {
    letGoAt.withLock { $0 = AVAudioTime.seconds(forHostTime: mach_absolute_time()) }
    DispatchQueue.global().asyncAfter(deadline: .now() + Self.arrivesWithin) { self.closeMicrophone() }
  }

  func drop() {
    work?.cancel()
    DispatchQueue.global().async { self.closeMicrophone() }
  }
}

private func locale(_ named: UnsafePointer<CChar>?) -> Locale {
  Locale(identifier: named.map { String(cString: $0) } ?? Locale.preferredLanguages.first ?? "en-US")
}

@_cdecl("plunge_hear_open")
public func open(_ named: UnsafePointer<CChar>?, _ file: UnsafePointer<CChar>?, _ atItsSpeed: Bool, _ say: @escaping Say, _ to: UnsafeMutableRawPointer?) -> UnsafeMutableRawPointer? {
  guard #available(macOS 26, *) else { return nil }
  let url = file.map { URL(fileURLWithPath: String(cString: $0)) }
  return Unmanaged.passRetained(Ear(locale(named), file: url, atItsSpeed: atItsSpeed, Listener(say: say, to: to)) as AnyObject).toOpaque()
}

@_cdecl("plunge_hear_finish")
public func finish(_ ear: UnsafeMutableRawPointer) {
  guard #available(macOS 26, *) else { return }
  (Unmanaged<AnyObject>.fromOpaque(ear).takeUnretainedValue() as? Ear)?.finish()
}

@_cdecl("plunge_hear_drop")
public func drop(_ ear: UnsafeMutableRawPointer) {
  guard #available(macOS 26, *) else { return }
  (Unmanaged<AnyObject>.fromOpaque(ear).takeRetainedValue() as? Ear)?.drop()
}

@_cdecl("plunge_hear_prepare")
public func prepare(_ named: UnsafePointer<CChar>?, _ withMicrophone: Bool, _ mayDownload: Bool, _ say: @escaping Say, _ to: UnsafeMutableRawPointer?) -> Bool {
  guard #available(macOS 26, *) else { return false }
  let (wanted, listener) = (locale(named), Listener(say: say, to: to))
  Task {
    defer { listener.hears(.gone) }
    do {
      guard let module = await Transcriber.knowing(wanted)?.module else { return listener.hears(.unknownLanguage, wanted.identifier) }
      if withMicrophone, let why = await whyNoMicrophone() { return listener.hears(why) }
      let missing = try await AssetInventory.assetInstallationRequest(supporting: [module])
      guard missing == nil || mayDownload else { return listener.hears(.notDownloaded, wanted.identifier) }
      try await missing?.downloadAndInstall()
      try await analyzer(module).prepareToAnalyze(in: SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [module]))
      listener.hears(.heard, wanted.identifier)
    } catch { listener.hears(.failed, error.localizedDescription) }
  }
  return true
}
