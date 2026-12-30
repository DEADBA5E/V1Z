import CoreVideo
import IOSurface
import VideoToolbox

/// The stream's encoder. The show draws each frame on a surface from `next`
/// and hands it back to `encode`; what comes out goes to `v1z_encoded`.
final class H264 {
    static let calls = V1zEncoders(
        start: { width, height, fps, mbps, keyframe, profile in
            H264(width: width, height: height, fps: fps, mbps: mbps, keyframe: keyframe, profile: profile).map { Unmanaged.passRetained($0).toOpaque() }
        },
        next: { Unmanaged<H264>.fromOpaque($0!).takeUnretainedValue().next() },
        encode: { Unmanaged<H264>.fromOpaque($0!).takeUnretainedValue().encode($1!, keyframe: $2) },
        stop: { Unmanaged<H264>.fromOpaque($0!).release() }
    )
    private static let inFlight = 4
    private static let mark: [UInt8] = [0, 0, 0, 1]

    private let session: VTCompressionSession
    private let pool: CVPixelBufferPool
    private let lock = NSLock()
    private var drawing: [UnsafeMutableRawPointer: CVPixelBuffer] = [:]

    private init?(width: UInt32, height: UInt32, fps: UInt32, mbps: UInt32, keyframe: UInt32, profile: UInt32) {
        let shape: [CFString: Any] = [
            kCVPixelBufferPixelFormatTypeKey: kCVPixelFormatType_32BGRA,
            kCVPixelBufferWidthKey: width,
            kCVPixelBufferHeightKey: height,
            kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary,
            kCVPixelBufferMetalCompatibilityKey: true,
        ]
        var session: VTCompressionSession?
        VTCompressionSessionCreate(allocator: nil, width: Int32(width), height: Int32(height), codecType: kCMVideoCodecType_H264, encoderSpecification: nil, imageBufferAttributes: shape as CFDictionary, compressedDataAllocator: nil, outputCallback: nil, refcon: nil, compressionSessionOut: &session)
        var pool: CVPixelBufferPool?
        CVPixelBufferPoolCreate(nil, nil, shape as CFDictionary, &pool)
        guard let session, let pool else { return nil }
        (self.session, self.pool) = (session, pool)
        let level = switch profile {
        case 0x64: kVTProfileLevel_H264_High_AutoLevel
        case 0x4d: kVTProfileLevel_H264_Main_AutoLevel
        default: kVTProfileLevel_H264_ConstrainedBaseline_AutoLevel
        }
        let bits = Int(mbps) * 1_000_000
        let settings: [CFString: Any] = [
            kVTCompressionPropertyKey_RealTime: true,
            kVTCompressionPropertyKey_AllowFrameReordering: false,
            kVTCompressionPropertyKey_ProfileLevel: level,
            kVTCompressionPropertyKey_AverageBitRate: bits,
            kVTCompressionPropertyKey_DataRateLimits: [bits / 8 * 3 / 2, 1],
            kVTCompressionPropertyKey_ExpectedFrameRate: fps,
            kVTCompressionPropertyKey_MaxKeyFrameIntervalDuration: keyframe,
        ]
        for (key, value) in settings {
            VTSessionSetProperty(session, key: key, value: value as CFTypeRef)
        }
        VTCompressionSessionPrepareToEncodeFrames(session)
    }

    deinit {
        VTCompressionSessionInvalidate(session)
    }

    private func next() -> UnsafeMutableRawPointer? {
        lock.lock()
        defer { lock.unlock() }
        guard drawing.count < Self.inFlight else { return nil }
        var buffer: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer)
        guard let buffer, let surface = CVPixelBufferGetIOSurface(buffer)?.takeUnretainedValue() else { return nil }
        let key = Unmanaged.passUnretained(surface).toOpaque()
        drawing[key] = buffer
        return key
    }

    private func encode(_ surface: UnsafeMutableRawPointer, keyframe: Bool) {
        lock.lock()
        let buffer = drawing.removeValue(forKey: surface)
        lock.unlock()
        guard let buffer else { return }
        let options = keyframe ? [kVTEncodeFrameOptionKey_ForceKeyFrame: true] as CFDictionary : nil
        let now = CMClockGetTime(CMClockGetHostTimeClock())
        VTCompressionSessionEncodeFrame(session, imageBuffer: buffer, presentationTimeStamp: now, duration: .invalid, frameProperties: options, infoFlagsOut: nil) { status, _, sample in
            if status == noErr, let sample { Self.send(sample) }
        }
    }

    /// VideoToolbox gives each NAL unit its length; the stream wants a start
    /// code before each, and the parameter sets before every keyframe.
    private static func send(_ sample: CMSampleBuffer) {
        guard let block = CMSampleBufferGetDataBuffer(sample), let format = CMSampleBufferGetFormatDescription(sample) else { return }
        let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[CFString: Any]]
        let keyframe = attachments?.first?[kCMSampleAttachmentKey_NotSync] as? Bool != true
        var unit: [UInt8] = []
        if keyframe {
            for i in 0..<2 {
                var set: UnsafePointer<UInt8>?
                var size = 0
                CMVideoFormatDescriptionGetH264ParameterSetAtIndex(format, parameterSetIndex: i, parameterSetPointerOut: &set, parameterSetSizeOut: &size, parameterSetCountOut: nil, nalUnitHeaderLengthOut: nil)
                if let set { unit += mark + UnsafeBufferPointer(start: set, count: size) }
            }
        }
        var bytes = [UInt8](repeating: 0, count: CMBlockBufferGetDataLength(block))
        guard CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: bytes.count, destination: &bytes) == noErr else { return }
        var at = 0
        while at + 4 <= bytes.count {
            let size = bytes[at..<at + 4].reduce(0) { $0 << 8 | Int($1) }
            guard size > 0, at + 4 + size <= bytes.count else { break }
            unit += mark + bytes[at + 4..<at + 4 + size]
            at += 4 + size
        }
        v1z_encoded(unit, unit.count, keyframe)
    }
}
