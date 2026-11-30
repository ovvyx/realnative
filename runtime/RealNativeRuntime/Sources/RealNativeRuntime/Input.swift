import SwiftUI

public enum RNKeyboard: Sendable { case `default`, email, number, decimal, phone, url }
public enum RNCapitalize: Sendable { case none, words, sentences, characters }
public enum RNReturnKey: Sendable { case `default`, done, go, next, search, send }

/// Text field, drawn the same on both platforms: body text in a 1-pt bordered box
/// with 8-pt corners, 12 × 12 padding, at least 48 tall. The keyboard and editing are the system's.
///
/// The value belongs to app logic: every edit is reported with `onChange`, and a value app logic sets
/// (cleared after saving, reformatted) replaces the text. The field keeps its own copy while typing so
/// the cursor does not jump.
public struct RNInput: View {
    let value: String
    let placeholder: String?
    let onChange: ((String) -> Void)?
    let onSubmit: (() -> Void)?
    let onFocus: (() -> Void)?
    let onBlur: (() -> Void)?
    let keyboard: RNKeyboard
    let capitalize: RNCapitalize
    let autocorrect: Bool?
    let returnKey: RNReturnKey
    let secure: Bool
    let multiline: Bool
    let maxLength: Int?
    let enabled: Bool
    let autoFocus: Bool
    let style: RNTextStyle
    let color: UInt32?
    let placeholderColor: UInt32?
    /// No box of its own (border, background, padding, minimum height): styled by its container.
    let plain: Bool

    @State private var text: String
    /// Edits reported to app logic whose answer has not come back yet (see `valueChanged`).
    @State private var sent: [String] = []
    @FocusState private var focused: Bool
    @State private var editingID = UUID()
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.rnMaxHeight) private var maxHeight

    public init(_ value: String, placeholder: String? = nil, onChange: ((String) -> Void)? = nil,
                onSubmit: (() -> Void)? = nil, onFocus: (() -> Void)? = nil, onBlur: (() -> Void)? = nil,
                keyboard: RNKeyboard = .default, capitalize: RNCapitalize = .sentences, autocorrect: Bool? = nil,
                returnKey: RNReturnKey = .default, secure: Bool = false, multiline: Bool = false,
                maxLength: Int? = nil, enabled: Bool = true, autoFocus: Bool = false,
                style: RNTextStyle = .body, color: UInt32? = nil, placeholderColor: UInt32? = nil, plain: Bool = false) {
        self.value = value
        self.placeholder = placeholder
        self.onChange = onChange
        self.onSubmit = onSubmit
        self.onFocus = onFocus
        self.onBlur = onBlur
        self.keyboard = keyboard
        self.capitalize = capitalize
        self.autocorrect = autocorrect
        self.returnKey = returnKey
        self.secure = secure
        self.multiline = multiline
        self.maxLength = maxLength
        self.enabled = enabled
        self.autoFocus = autoFocus
        self.style = style
        self.color = color
        self.placeholderColor = placeholderColor
        self.plain = plain
        _text = State(initialValue: value)
    }

    public var body: some View {
        let k = RNTextScale.factor(typeSize)
        let font = Font.custom(style.font, fixedSize: style.size * k)
        let prompt = placeholder.map {
            Text(verbatim: $0).foregroundStyle(placeholderColor.map { Color(rgb: $0) } ?? RNColor.placeholder)
        }
        let field = Group {
            if secure {
                SecureField(text: $text, prompt: prompt) { EmptyView() }
            } else {
                TextField(text: $text, prompt: prompt, axis: multiline ? .vertical : .horizontal) { EmptyView() }
                    .lineLimit(multiline ? 1...maxLines(k) : 1...1)
            }
        }
        .font(font)
        .foregroundStyle(color.map { Color(rgb: $0) } ?? RNColor.text)
        .textFieldStyle(.plain)
        .keyboardType(keyboard.uiKit)
        .textInputAutocapitalization(capitalize.swiftUI)
        .autocorrectionDisabled(autocorrect == false)
        .submitLabel(returnKey.swiftUI)
        .onSubmit { onSubmit?() }
        .focused($focused)
        .disabled(!enabled)
        boxed(field)
        .opacity(enabled ? 1 : 0.5)
        .contentShape(Rectangle())
        .onTapGesture { if enabled { focused = true } }
        .onChange(of: text) { _, new in
            if let maxLength, new.count > maxLength {
                text = String(new.prefix(maxLength))
                return
            }
            if new != value {
                sent.append(new)
                onChange?(new)
            }
        }
        .onChange(of: value) { _, new in valueChanged(new) }
        .onChange(of: focused) { _, now in
            RNEditing.shared.set(editingID, now)
            now ? onFocus?() : onBlur?()
        }
        .onAppear { if autoFocus { focused = true } }
        .onDisappear { RNEditing.shared.set(editingID, false) }
    }

    /// A value from app logic. While typing fast, answers to earlier edits arrive after newer
    /// keystrokes: such an echo of an earlier edit is skipped. Any other value (cleared after saving,
    /// reformatted) replaces the text.
    private func valueChanged(_ new: String) {
        if new == text {
            sent.removeAll()
        } else if let i = sent.firstIndex(of: new) {
            sent.removeFirst(i + 1)
        } else {
            sent.removeAll()
            text = new
        }
    }

    /// The lines that fit the box's `max_height` (the text scrolls beyond them); no limit without one.
    private func maxLines(_ k: CGFloat) -> Int {
        guard let maxHeight else { return Int.max }
        let line = UIFont(name: style.font, size: style.size * k)?.lineHeight ?? style.size * k * 1.2
        let box = plain ? 0 : 24
        return max(1, Int((maxHeight - CGFloat(box)) / line))
    }

    @ViewBuilder private func boxed(_ field: some View) -> some View {
        if plain {
            field
        } else {
            field
                .padding(12)
                .frame(minHeight: 48, alignment: multiline ? .topLeading : .leading)
                .background(RNColor.inputBackground, in: RoundedRectangle(cornerRadius: 8))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(focused ? RNColor.accent : RNColor.border, lineWidth: 1))
        }
    }
}

extension RNKeyboard {
    var uiKit: UIKeyboardType {
        switch self {
        case .default: .default
        case .email: .emailAddress
        case .number: .numberPad
        case .decimal: .decimalPad
        case .phone: .phonePad
        case .url: .URL
        }
    }
}

extension RNCapitalize {
    var swiftUI: TextInputAutocapitalization {
        switch self {
        case .none: .never
        case .words: .words
        case .sentences: .sentences
        case .characters: .characters
        }
    }
}

extension RNReturnKey {
    var swiftUI: SubmitLabel {
        switch self {
        case .default: .return
        case .done: .done
        case .go: .go
        case .next: .next
        case .search: .search
        case .send: .send
        }
    }
}
