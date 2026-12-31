import SwiftUI

/// A heading over a card, like a section in a grouped form.
struct Titled<Note: View, Content: View>: View {
    let title: String
    let note: Note
    let content: Content

    init(_ title: String, @ViewBuilder content: () -> Content, @ViewBuilder note: () -> Note = { EmptyView() }) {
        self.title = title
        self.note = note()
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline) {
                Text(title).font(.headline).accessibilityAddTraits(.isHeader)
                Spacer()
                note.font(.callout).foregroundStyle(.secondary)
            }
            .padding(.horizontal, 6)
            content
        }
    }
}

extension View {
    func card(padding: Double = 14, tint: Color? = nil) -> some View {
        self.padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(tint.map { AnyShapeStyle($0.opacity(0.1)) } ?? AnyShapeStyle(.primary.opacity(0.04)), in: Card.shape)
    }
}

enum Card {
    static let shape = RoundedRectangle(cornerRadius: 12, style: .continuous)
}

/// A whole card you can click.
struct CardButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Highlight(isPressed: configuration.isPressed, shape: Card.shape) { configuration.label.card() }
    }
}

/// A row in a card you can click.
struct RowButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Highlight(isPressed: configuration.isPressed, shape: RoundedRectangle(cornerRadius: 7, style: .continuous)) {
            configuration.label.padding(.horizontal, 8).padding(.vertical, 6)
        }
    }
}

private struct Highlight<Label: View>: View {
    let isPressed: Bool
    let shape: RoundedRectangle
    @ViewBuilder let label: Label
    @State private var isHovered = false

    var body: some View {
        label
            .background(.primary.opacity(isPressed ? 0.1 : isHovered ? 0.05 : 0), in: shape)
            .contentShape(shape)
            .onHover { isHovered = $0 }
    }
}
