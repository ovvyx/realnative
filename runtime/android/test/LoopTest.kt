package dev.realnative.runtime

import org.junit.Assert.assertEquals
import org.junit.Test

/** Same values as LoopTests.swift: both platforms draw repeating effects from one formula. */
class LoopTest {
    @Test fun pulse() {
        assertEquals(1.0, RNLoop.pulse(0.0, 1.2, 800.0), 1e-9)
        assertEquals(1.2, RNLoop.pulse(800.0, 1.2, 800.0), 1e-9)
        assertEquals(1.1, RNLoop.pulse(400.0, 1.2, 800.0), 1e-9)
        assertEquals(1.0, RNLoop.pulse(1600.0, 1.2, 800.0), 1e-9)
    }
}
