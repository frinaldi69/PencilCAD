// Uses the app in the simulator as a person's fingers would, and takes a picture after each step for
// someone to look at (try-simulator.sh). It checks only that the app stays up. The app draws its
// whole interface itself, so UIKit knows none of its buttons: they are found by their places on an
// 11-inch iPad held sideways, 1210 x 834 points, under a status bar of 24 or 32 points.

import UIKit
import XCTest

final class Fingers: XCTestCase {
    @MainActor private lazy var app = XCUIApplication()
    private let environment = ProcessInfo.processInfo.environment
    private var pictures = 0

    /// XCTest waits before and after each touch until the app rests, for up to a minute, and on a slow
    /// Mac that adds up to more than an hour. Its own way out isn't public, so this takes the wait
    /// away; a tap and a picture wait by the clock instead.
    override class func setUp() {
        super.setUp()
        let nothing: @convention(block) (AnyObject, Bool, Bool) -> Void = { _, _, _ in }
        let process: AnyClass? = NSClassFromString("XCUIApplicationProcess")
        for wait in ["waitForQuiescenceIncludingAnimationsIdle:", "waitForQuiescenceIncludingAnimationsIdle:isPreEvent:"] {
            guard let method = class_getInstanceMethod(process, NSSelectorFromString(wait)) else { continue }
            method_setImplementation(method, imp_implementationWithBlock(unsafeBitCast(nothing, to: AnyObject.self)))
            print("Touches don't wait for the app to rest (\(wait))")
        }
    }

    @MainActor private func at(_ x: CGFloat, _ y: CGFloat) -> XCUICoordinate {
        app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: x, dy: y))
    }

    @MainActor private func tap(_ x: CGFloat, _ y: CGFloat) {
        at(x, y).tap()
        Thread.sleep(forTimeInterval: 1)
    }

    @MainActor private func drag(_ x: CGFloat, _ y: CGFloat, _ toX: CGFloat, _ toY: CGFloat) {
        at(x, y).press(forDuration: 0.02, thenDragTo: at(toX, toY))
    }

    /// Beside the design, where a tap closes a menu.
    @MainActor private func tapNothing() {
        tap(330, 700)
    }

    /// Where a simulator's program may write: in the Mac's own folders.
    private func write(_ data: Data?, _ name: String) {
        guard let folder = environment["PICTURES"] else { return }
        try? data?.write(to: URL(fileURLWithPath: folder).appendingPathComponent(name))
    }

    @MainActor private func picture(_ name: String) {
        Thread.sleep(forTimeInterval: 2.5)
        pictures += 1
        // Drawn again, since the picture itself lies on its side.
        let screen = XCUIScreen.main.screenshot().image
        let upright = UIGraphicsImageRenderer(size: screen.size).pngData { _ in screen.draw(at: .zero) }
        write(upright, String(format: "finger-%02d-%@.png", pictures, name))
        XCTAssertEqual(app.state, .runningForeground, "the app is gone at \(name)")
    }

    /// Presses the first of these buttons that iOS shows, in its own dialogs and keyboard. They come
    /// from other programs, which a slow Mac takes long to start. By its place, since XCTest's own tap
    /// ends the test where it can't tell what covers a button.
    @MainActor private func press(_ names: [String], in place: XCUIElement, within seconds: TimeInterval = 90) {
        let end = Date(timeIntervalSinceNow: seconds)
        repeat {
            for name in names {
                let button = place.buttons[name].firstMatch
                if button.exists {
                    tap(button.frame.midX, button.frame.midY)
                    return
                }
            }
            Thread.sleep(forTimeInterval: 0.5)
        } while Date() < end
        missing(names[0])
    }

    /// Picks the file of this kind in iOS's own dialog after opening these places, or closes that. The
    /// dialog begins with the recent files, which a simulator doesn't list.
    @MainActor private func pick(_ ending: String, in places: [String]) {
        for place in places {
            let cell = app.cells.matching(NSPredicate(format: "label BEGINSWITH %@ OR identifier BEGINSWITH %@", place, place)).firstMatch
            guard cell.waitForExistence(timeout: 90) else { missing(place); break }
            tap(cell.frame.midX, cell.frame.midY)
        }
        let file = app.cells.matching(NSPredicate(format: "identifier CONTAINS[c] %@ OR label CONTAINS[c] %@", ending, ending)).firstMatch
        if file.waitForExistence(timeout: 30) {
            picture("dialog")
            tap(file.frame.midX, file.frame.midY)
            // A tap opens a file, or only marks it for this button.
            Thread.sleep(forTimeInterval: 2)
            let open = app.buttons["Open"].firstMatch
            if open.exists { tap(open.frame.midX, open.frame.midY) }
        } else {
            missing(ending)
            press(["Cancel", "Close"], in: app)
        }
    }

    /// Sweeps iOS's own dialog off the screen by its bar, as people close one, or presses its button
    /// when it stays.
    @MainActor private func sweepAway() {
        _ = app.navigationBars.firstMatch.waitForExistence(timeout: 90)
        // The bar over the files, not the one over the places beside them.
        let bars = app.navigationBars.allElementsBoundByIndex.map(\.frame)
        guard let bar = bars.max(by: { $0.width < $1.width }) else { return missing("bar") }
        drag(bar.midX, bar.midY, bar.midX, 820)
        Thread.sleep(forTimeInterval: 2)
        if app.navigationBars.firstMatch.exists { press(["Cancel", "Close"], in: app) }
    }

    /// Writes down all that iOS knows of the screen, to find there what a step looked for.
    @MainActor private func missing(_ name: String) {
        write(Data(app.debugDescription.utf8), String(format: "finger-%02d-has-no-%@.txt", pictures, name))
    }

    /// Starts the app with a STEP file: the options, then the part.
    @MainActor private func openPart() {
        app.launchArguments = [environment["PART"]].compactMap { $0 }
        app.launch()
        Thread.sleep(forTimeInterval: 10)
        picture("upright")
        tap(564, 717)
        Thread.sleep(forTimeInterval: 10)
        picture("part")
    }

    @MainActor func testFingers() {
        continueAfterFailure = true
        openPart()
        XCUIDevice.shared.orientation = .landscapeLeft
        Thread.sleep(forTimeInterval: 2)

        // Fitted to the view, picked and turned.
        tap(547, 739)
        picture("sideways")
        tap(737, 466)
        picture("tap")
        tapNothing()
        app.pinch(withScale: 2, velocity: 1.5)
        picture("pinch")
        drag(330, 700, 480, 620)
        picture("turn")
        at(605, 440).press(forDuration: 1)
        picture("hold")
        tapNothing()
        tap(281, 214)
        picture("browser-folded")
        tap(24, 214)

        // A design of its own: File > New Design, a rectangle on the ground, extruded.
        tap(185, 49)
        picture("file-menu")
        tap(239, 84)
        tap(143, 128)
        tap(662, 438)
        picture("sketch")
        tap(184, 122)
        drag(520, 380, 700, 520)
        picture("rectangle")
        // Undone, and drawn again by its sizes: a corner, the width's box, then 35 and 20 on the pad.
        tap(251, 49)
        tap(560, 600)
        tap(569, 623)
        tap(142, 528)
        tap(86, 480)
        tap(170, 720)
        tap(86, 528)
        tap(30, 576)
        picture("sizes")
        tap(170, 720)
        tap(1078, 128)
        tap(216, 122)
        picture("extrude")
        tap(1110, 580)
        picture("number-pad")
        tap(1067, 343)
        tap(1067, 295)
        picture("25")
        tap(1151, 487)
        press(["Continue"], in: app, within: 3)
        picture("keyboard")
        press(["Return", "return", "Done"], in: app.keyboards.firstMatch)
        // The interface comes down again with the keyboard.
        let end = Date(timeIntervalSinceNow: 20)
        while app.keyboards.firstMatch.exists, Date() < end { Thread.sleep(forTimeInterval: 0.5) }
        picture("body")

        // iOS's own file dialogs.
        tap(185, 49)
        tap(239, 335)
        picture("save-dialog")
        press(["Move", "Save", "Export"], in: app)
        picture("saved")
        tap(185, 49)
        tap(239, 234)
        picture("open-dialog")
        sweepAway()
        picture("swept-away")
        // File > Export > Mesh > STL, and its Save.
        tap(185, 49)
        tap(239, 496)
        tap(447, 526)
        picture("export-menu")
        tap(655, 556)
        tap(1153, 569)
        picture("export-dialog")
        press(["Move", "Save", "Export"], in: app)
        picture("exported")

        // Away to the Home Screen and back.
        XCUIDevice.shared.press(.home)
        Thread.sleep(forTimeInterval: 3)
        app.activate()
        picture("back")
        XCUIDevice.shared.orientation = .portrait
        picture("upright-again")
        // A slow Mac's screen may lag behind the app.
        Thread.sleep(forTimeInterval: 10)
        picture("upright-later")
    }

    /// A file in the app's own folder, where try-simulator.sh puts one: Open on the start page. After
    /// testFingers, whose places a question about this unsaved design would cover.
    @MainActor func testPickedFile() {
        continueAfterFailure = true
        app.launch()
        Thread.sleep(forTimeInterval: 10)
        XCUIDevice.shared.orientation = .landscapeLeft
        Thread.sleep(forTimeInterval: 2)
        tap(39, 228)
        pick("stl", in: ["On My iPad", "PencilCAD"])
        picture("picked")
        // Its unit: millimetres.
        tap(753, 424)
        Thread.sleep(forTimeInterval: 10)
        picture("mesh")
        XCUIDevice.shared.orientation = .portrait
    }

    /// Turned over and over, also after a visit to the Home Screen. The interface has to follow by
    /// itself, with no touch that has it drawn again; the later picture tells slow from never.
    @MainActor func testTurning() {
        continueAfterFailure = true
        if app.state != .runningForeground { openPart() }
        turn("first")
        XCUIDevice.shared.press(.home)
        Thread.sleep(forTimeInterval: 3)
        app.activate()
        picture("returned")
        turn("returned")
        turn("last")
    }

    @MainActor private func turn(_ name: String) {
        for (way, orientation) in [("sideways", UIDeviceOrientation.landscapeLeft), ("upright", .portrait)] {
            XCUIDevice.shared.orientation = orientation
            picture("\(name)-\(way)")
            Thread.sleep(forTimeInterval: 5)
            picture("\(name)-\(way)-later")
        }
    }

    /// Goes on where the other test ended, with what XCTest may fail at. Its two-finger tap finds no
    /// place in an app that draws all of its interface itself; a pinch that hardly moves is one too.
    @MainActor func testTwoFingers() {
        continueAfterFailure = true
        if app.state != .runningForeground { openPart() }
        app.pinch(withScale: 1.01, velocity: 7)
        picture("two-fingers")
        tap(330, 900)
        tap(330, 900)
        // Drawn in by its corner, to a window among others.
        at(829, 1205).press(forDuration: 0.1, thenDragTo: at(620, 900))
        Thread.sleep(forTimeInterval: 5)
        picture("window")
    }
}
