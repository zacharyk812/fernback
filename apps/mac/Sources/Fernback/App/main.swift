import SwiftUI

#if DEBUG
if let folder = LaunchOptions.current.renderFolder {
    ScreenRenderer.run(into: folder)
}
#endif
FernbackApp.main()
