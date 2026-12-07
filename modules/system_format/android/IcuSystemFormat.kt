// Adapter: SystemFormat contract → android.icu.text formatters with the user's settings. No logic.
package dev.realnative.nm.system_format

import android.content.Context
import android.icu.text.DateFormat
import android.icu.text.DateTimePatternGenerator
import android.icu.text.DecimalFormat
import android.icu.text.NumberFormat
import android.icu.text.RelativeDateTimeFormatter
import android.icu.text.RelativeDateTimeFormatter.AbsoluteUnit
import android.icu.text.RelativeDateTimeFormatter.Direction
import android.icu.text.RelativeDateTimeFormatter.RelativeUnit
import android.icu.text.SimpleDateFormat
import android.icu.util.TimeZone
import android.icu.util.ULocale
import java.util.Date
import java.util.Locale
import uniffi.system_format.Style
import uniffi.system_format.SystemFormat
import uniffi.system_format.TimeUnit

class IcuSystemFormat(context: Context) : SystemFormat {
    private val context = context.applicationContext

    /** The system's format locale with only the language replaced (the region's formats stay). */
    private fun locale(language: String): ULocale {
        val current = ULocale.forLocale(Locale.getDefault(Locale.Category.FORMAT))
        if (language.isEmpty()) return current
        val wanted = ULocale.forLanguageTag(language)
        if (wanted.language == current.language) return current
        return ULocale.Builder().setLocale(current).setLanguage(wanted.language)
            .setScript(wanted.script).apply { if (wanted.country.isNotEmpty()) setRegion(wanted.country) }
            .build()
    }

    private fun style(s: Style): Int = when (s) {
        Style.NONE -> DateFormat.NONE
        Style.SHORT -> DateFormat.SHORT
        Style.MEDIUM -> DateFormat.MEDIUM
        Style.LONG -> DateFormat.LONG
        Style.FULL -> DateFormat.FULL
    }

    override fun dateTime(epochMs: Long, timeZone: String, date: Style, time: Style, language: String): String {
        if (date == Style.NONE && time == Style.NONE) return ""
        val loc = locale(language)
        val f = DateFormat.getDateTimeInstance(style(date), style(time), loc)
        if (time != Style.NONE && f is SimpleDateFormat) f.applyPattern(withClock(f.toPattern(), date, time, loc))
        f.timeZone = TimeZone.getTimeZone(timeZone)
        return f.format(Date(epochMs))
    }

    /**
     * ICU styles follow the locale's clock; the system setting may differ. Then the time part is
     * rebuilt from a skeleton in the other clock and joined to the date the locale's way.
     */
    private fun withClock(pattern: String, date: Style, time: Style, loc: ULocale): String {
        val h24 = uses24HourClock()
        val fields = pattern.replace(Regex("'[^']*'"), "")
        if (h24 == !(fields.contains('h') || fields.contains('K'))) return pattern
        val gen = DateTimePatternGenerator.getInstance(loc)
        val skeleton = (if (h24) "H" else "h") + "mm" + (if (time == Style.SHORT) "" else "ss") +
            (if (time == Style.LONG || time == Style.FULL) "z" else "")
        val timePattern = gen.getBestPattern(skeleton)
        if (date == Style.NONE) return timePattern
        val datePattern = (DateFormat.getDateInstance(style(date), loc) as? SimpleDateFormat)?.toPattern()
            ?: return pattern
        return gen.dateTimeFormat.replace("{1}", datePattern).replace("{0}", timePattern)
    }

    override fun relative(value: Long, unit: TimeUnit, language: String): String {
        val f = RelativeDateTimeFormatter.getInstance(locale(language))
        val direction = if (value < 0) Direction.LAST else Direction.NEXT
        // Named words where the language has them: "now", "yesterday", "next week".
        val absolute = when (unit) {
            TimeUnit.DAY -> AbsoluteUnit.DAY
            TimeUnit.WEEK -> AbsoluteUnit.WEEK
            TimeUnit.MONTH -> AbsoluteUnit.MONTH
            TimeUnit.YEAR -> AbsoluteUnit.YEAR
            else -> null
        }
        if (value == 0L && unit == TimeUnit.SECOND) return f.format(Direction.PLAIN, AbsoluteUnit.NOW)
        if (absolute != null && value in -1L..1L) {
            val d = when (value) { -1L -> Direction.LAST; 0L -> Direction.THIS; else -> Direction.NEXT }
            return f.format(d, absolute)
        }
        val relative = when (unit) {
            TimeUnit.SECOND -> RelativeUnit.SECONDS
            TimeUnit.MINUTE -> RelativeUnit.MINUTES
            TimeUnit.HOUR -> RelativeUnit.HOURS
            TimeUnit.DAY -> RelativeUnit.DAYS
            TimeUnit.WEEK -> RelativeUnit.WEEKS
            TimeUnit.MONTH -> RelativeUnit.MONTHS
            TimeUnit.YEAR -> RelativeUnit.YEARS
        }
        return f.format(Math.abs(value).toDouble(), direction, relative)
    }

    override fun decimal(value: Double, fractionDigits: UByte, language: String): String {
        val f = NumberFormat.getInstance(locale(language))
        f.minimumFractionDigits = fractionDigits.toInt()
        f.maximumFractionDigits = fractionDigits.toInt()
        if (f is DecimalFormat) f.roundingMode = android.icu.math.BigDecimal.ROUND_HALF_UP
        return f.format(value)
    }

    override fun uses24HourClock(): Boolean = android.text.format.DateFormat.is24HourFormat(context)

    override fun timeZone(): String = java.util.TimeZone.getDefault().id

    override fun locale(): String = Locale.getDefault(Locale.Category.FORMAT).toLanguageTag()
}
