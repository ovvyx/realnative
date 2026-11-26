// Snap points and the resting offset of a scroll view. Pure; mirrors Snap.swift
// (runtime/RealNativeRuntime) 1:1. Shared cases: runtime/conformance/snap-cases.json.
package dev.realnative.runtime

import kotlin.math.abs
import kotlin.math.ceil

enum class RNSnapAlignment { START, CENTER, END }

object RNSnap {
    /** Snap points within 0…max, sorted. See Snap.swift for the rules. */
    fun points(
        interval: Double?, offsets: List<Double>?, align: RNSnapAlignment, viewport: Double, max: Double,
        snapToStart: Boolean = true, snapToEnd: Boolean = true,
    ): List<Double> {
        val p = mutableListOf<Double>()
        if (interval != null && interval > 0) {
            val shift = when (align) {
                RNSnapAlignment.START -> 0.0
                RNSnapAlignment.CENTER -> -(viewport - interval) / 2
                RNSnapAlignment.END -> -(viewport - interval)
            }
            var k = ceil(-shift / interval)
            while (shift + k * interval <= max) { p.add(shift + k * interval); k += 1 }
            p.add(0.0); p.add(max)
        } else if (offsets != null) {
            offsets.forEach { p.add(it.coerceIn(0.0, max)) }
            if (snapToStart) p.add(0.0)
            if (snapToEnd) p.add(max)
        }
        return p.distinct().sorted()
    }

    /** Where the scroll view comes to rest. See Snap.swift for the rules. */
    fun target(
        points: List<Double>, current: Double, projected: Double, direction: Int, nextOnly: Boolean,
        freeBefore: Double? = null, freeAfter: Double? = null,
    ): Double {
        if (points.isEmpty()) return projected
        if (freeBefore != null && projected < freeBefore) return projected
        if (freeAfter != null && projected > freeAfter) return projected
        val eps = 0.5
        if (nextOnly && direction > 0) return points.firstOrNull { it > current + eps } ?: points.last()
        if (nextOnly && direction < 0) return points.lastOrNull { it < current - eps } ?: points.first()
        val to = if (nextOnly) current else projected
        return points.minByOrNull { abs(it - to) } ?: to
    }

    /** Scale of a fling's travel for a deceleration rate, relative to the default 0.998. */
    fun decelerationFactor(rate: Double): Double = (rate / (1 - rate)) / (0.998 / (1 - 0.998))
}
