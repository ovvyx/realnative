package dev.realnative.runtime

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.SharedPreferences
import android.database.Cursor
import android.net.Uri

/** The application context, available before `Application.onCreate` (set by [RNAppInit]). */
object RNApp {
    lateinit var context: Context
        internal set

    /** Runtime preferences (the stored language choice, …). */
    val prefs: SharedPreferences by lazy { context.getSharedPreferences("realnative", Context.MODE_PRIVATE) }
}

/**
 * Created by the system before `Application.onCreate` (merged from the runtime's manifest): captures
 * the application context, so the runtime needs no setup call. Serves no data.
 */
class RNAppInit : ContentProvider() {
    override fun onCreate(): Boolean {
        RNApp.context = context!!.applicationContext
        return true
    }

    override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?): Cursor? = null
    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, s: String?, a: Array<out String>?): Int = 0
    override fun update(uri: Uri, values: ContentValues?, s: String?, a: Array<out String>?): Int = 0
}
