// Adapter: Clipboard contract → android.content.ClipboardManager.
package dev.realnative.nm.clipboard

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import uniffi.clipboard.Clipboard

class SystemClipboard(context: Context) : Clipboard {
    private val manager = context.applicationContext.getSystemService(ClipboardManager::class.java)

    override fun setText(text: String) {
        manager.setPrimaryClip(ClipData.newPlainText("text", text))
    }

    override fun text(): String? =
        manager.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text?.toString()
}
