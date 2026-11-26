/// Holds a screen model that is created exactly once per view identity.
///
/// `@State private var model = Model()` re-evaluates `Model()` on every SwiftUI view re-init,
/// creating a throw-away app-logic object and extra FFI calls (ADR-0003). Generated routes use
/// `@State private var model = RNLazy { Model() }`: the closure runs once, on first access.
@MainActor
public final class RNLazy<T> {
    private var stored: T?
    private let make: () -> T

    public init(_ make: @escaping () -> T) {
        self.make = make
    }

    public var value: T {
        if let stored { return stored }
        let created = make()
        stored = created
        return created
    }
}
