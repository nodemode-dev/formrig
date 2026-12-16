package ai.nodemode.formrig

import android.app.Application

class FormrigApp : Application() {
    val engine: Engine by lazy { Engine(this) }
}
