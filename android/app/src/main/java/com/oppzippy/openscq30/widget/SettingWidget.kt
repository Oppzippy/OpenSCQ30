package com.oppzippy.openscq30.widget

import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import androidx.glance.Button
import androidx.glance.ColorFilter
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.GlanceTheme
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.LocalContext
import androidx.glance.LocalGlanceId
import androidx.glance.LocalSize
import androidx.glance.action.Action
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetManager
import androidx.glance.appwidget.RadioButton
import androidx.glance.appwidget.SizeMode
import androidx.glance.appwidget.Switch
import androidx.glance.appwidget.action.actionSendBroadcast
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.action.actionStartService
import androidx.glance.appwidget.components.CircleIconButton
import androidx.glance.appwidget.components.Scaffold
import androidx.glance.appwidget.components.TitleBar
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.lazy.LazyColumn
import androidx.glance.appwidget.lazy.items
import androidx.glance.appwidget.provideContent
import androidx.glance.appwidget.state.updateAppWidgetState
import androidx.glance.background
import androidx.glance.currentState
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextAlign
import androidx.glance.text.TextStyle
import com.oppzippy.openscq30.R
import com.oppzippy.openscq30.features.soundcoredevice.service.ConnectionStatus
import com.oppzippy.openscq30.features.soundcoredevice.service.DeviceService
import com.oppzippy.openscq30.lib.bindings.OpenScq30Session
import com.oppzippy.openscq30.lib.bindings.translateDeviceModel
import com.oppzippy.openscq30.lib.bindings.translateSettingId
import com.oppzippy.openscq30.lib.wrapper.PairedDevice
import com.oppzippy.openscq30.lib.wrapper.Select
import com.oppzippy.openscq30.lib.wrapper.Setting
import com.oppzippy.openscq30.lib.wrapper.Value
import com.oppzippy.openscq30.lib.wrapper.toValue
import com.oppzippy.openscq30.ui.theme.OpenSCQ30GlanceTheme
import dagger.hilt.EntryPoint
import dagger.hilt.InstallIn
import dagger.hilt.android.EntryPointAccessors
import dagger.hilt.components.SingletonComponent
import java.math.BigDecimal
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

@Serializable
sealed class SettingWidgetState {
    @Serializable
    data class Disconnected(val pairedDevices: List<PairedDevice>) : SettingWidgetState()

    @Serializable
    data class Connecting(val deviceName: String) : SettingWidgetState()

    @Serializable
    data class ConnectedUnconfigured(val deviceName: String) : SettingWidgetState()

    @Serializable
    data class Connected(val deviceName: String, val settings: List<Pair<String, Setting?>>) : SettingWidgetState()
}

class SettingWidget : GlanceAppWidget() {
    companion object {
        const val TAG = "SettingWidget"
        val STATE_KEY = stringPreferencesKey("setting")
        val COMPACT_LAYOUT_KEY = booleanPreferencesKey("compactLayout")

        fun settingIdsKey(deviceModel: String): Preferences.Key<Set<String>> =
            stringSetPreferencesKey("settingIds-$deviceModel")
    }

    override val sizeMode: SizeMode = SizeMode.Exact

    @EntryPoint
    @InstallIn(SingletonComponent::class)
    interface SettingWidgetHiltEntryPoint {
        fun preferences(): com.oppzippy.openscq30.features.preferences.Preferences
    }

    override suspend fun provideGlance(context: Context, id: GlanceId) {
        // see: [Feature Request] Support for Hilt in GlanceAppWidget https://issuetracker.google.com/issues/218520083
        val hiltEntryPoint =
            EntryPointAccessors.fromApplication<SettingWidgetHiltEntryPoint>(context.applicationContext)
        val applicationPreferences = hiltEntryPoint.preferences()

        provideContent {
            val widgetPreferences = currentState<Preferences>()
            val state: SettingWidgetState? =
                widgetPreferences[STATE_KEY]?.let { Json.decodeFromString<SettingWidgetState?>(it) }
            val prefersDynamicColor by applicationPreferences.dynamicColorFlow.collectAsState()
            val isCompactLayout = widgetPreferences[COMPACT_LAYOUT_KEY] ?: false

            Content(
                context = context,
                state = state,
                prefersDynamicColor = prefersDynamicColor,
                isCompactLayout = isCompactLayout,
            )
        }
    }

    suspend fun updatePairedDevices(context: Context, pairedDevices: List<PairedDevice>) {
        val manager = GlanceAppWidgetManager(context)
        manager.getGlanceIds(javaClass).forEach { glanceId ->
            var isChanged = false
            updateAppWidgetState(context, glanceId) { preferences ->
                preferences[STATE_KEY]?.let { stateJson ->
                    isChanged = try {
                        val state = Json.decodeFromString<SettingWidgetState>(stateJson)
                        state is SettingWidgetState.Disconnected
                    } catch (ex: Exception) {
                        Log.w(TAG, "error decoding widget state", ex)
                        true
                    }
                    if (isChanged) {
                        preferences[STATE_KEY] =
                            Json.encodeToString<SettingWidgetState>(
                                SettingWidgetState.Disconnected(pairedDevices = pairedDevices),
                            )
                    }
                }
            }
            if (isChanged) {
                update(context, glanceId)
            }
        }
    }

    suspend fun updateAllConnectionStatus(
        context: Context,
        session: OpenScq30Session,
        connectionStatus: ConnectionStatus,
    ) {
        val manager = GlanceAppWidgetManager(context)

        manager.getGlanceIds(javaClass).forEach { glanceId ->
            updateConnectionStatus(context, session, connectionStatus, glanceId)
        }
    }

    suspend fun updateConnectionStatus(
        context: Context,
        session: OpenScq30Session,
        connectionStatus: ConnectionStatus,
        glanceId: GlanceId,
    ) {
        var isChanged = false
        updateAppWidgetState(context, glanceId) { preferences ->
            val newState = when (connectionStatus) {
                ConnectionStatus.Disconnected,
                ConnectionStatus.AwaitingConnection,
                -> SettingWidgetState.Disconnected(session.pairedDevices())

                is ConnectionStatus.Connecting -> SettingWidgetState.Connecting(connectionStatus.macAddress)

                is ConnectionStatus.Connected -> {
                    try {
                        val device = connectionStatus.deviceManager.device
                        val settingIds = preferences[settingIdsKey(device.model())]

                        if (settingIds.isNullOrEmpty()) {
                            SettingWidgetState.ConnectedUnconfigured(
                                deviceName = translateDeviceModel(device.model()),
                            )
                        } else {
                            SettingWidgetState.Connected(
                                deviceName = translateDeviceModel(device.model()),
                                settings = settingIds.map { settingId ->
                                    Pair(
                                        settingId,
                                        device.setting(settingId),
                                    )
                                },
                            )
                        }
                    } catch (ex: IllegalStateException) {
                        Log.w(
                            TAG,
                            "device was closed, assuming we're actually disconnected",
                            ex,
                        )
                        SettingWidgetState.Disconnected(emptyList())
                    }
                }
            }

            val jsonEncodedState = Json.encodeToString(newState)
            if (jsonEncodedState != preferences[STATE_KEY]) {
                preferences[STATE_KEY] = jsonEncodedState
                isChanged = true
            }
        }
        if (isChanged) {
            Log.d(TAG, "glance widget $glanceId changed, updating")
            update(context, glanceId)
        }
    }
}

@Composable
private fun Content(
    context: Context,
    state: SettingWidgetState?,
    prefersDynamicColor: Boolean,
    isCompactLayout: Boolean,
) {
    OpenSCQ30GlanceTheme(dynamicColor = prefersDynamicColor) {
        Scaffold(
            modifier = GlanceModifier.fillMaxSize(),
            titleBar = {
                val titleText = when (state) {
                    is SettingWidgetState.Connected -> state.deviceName
                    is SettingWidgetState.ConnectedUnconfigured -> state.deviceName
                    is SettingWidgetState.Connecting -> state.deviceName
                    is SettingWidgetState.Disconnected, null -> context.getString(R.string.disconnected)
                }

                // Smaller title bar with less padding when displaying multiple settings so that more fit without having
                // to scroll down
                if (state is SettingWidgetState.Connected && state.settings.size > 1) {
                    Row(
                        modifier = GlanceModifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Image(
                            modifier = GlanceModifier.size(24.dp),
                            provider = ImageProvider(R.drawable.openscq30_logo_foreground),
                            contentDescription = "",
                            colorFilter = ColorFilter.tint(GlanceTheme.colors.onSurface),
                        )
                        Spacer(GlanceModifier.width(4.dp))
                        Text(
                            titleText,
                            modifier = GlanceModifier.defaultWeight(),
                            style = TextStyle(
                                color = GlanceTheme.colors.onSurface,
                                fontWeight = FontWeight.Medium,
                                fontSize = 16.sp,
                            ),
                            maxLines = 1,
                        )
                        CircleIconButton(
                            modifier = GlanceModifier.size(32.dp),
                            imageProvider = ImageProvider(R.drawable.arrow_back_24px),
                            contentDescription = context.getString(R.string.disconnect),
                            backgroundColor = null,
                            // Not sure why, but for some reason actions don't seem to work when the CircleIconButton
                            // is in the TitleBar. If I copy the button from here and put it somewhere else, it works in
                            // the other location, but not here. As a workaround, we can pass a function instead and
                            // directly call context.sendBroadcast. It's a very strange issue, so it's possible I'm
                            // doing something wrong.
                            onClick = { sendDisconnect(context) },
                        )
                    }
                } else {
                    TitleBar(
                        startIcon = ImageProvider(R.drawable.openscq30_logo_foreground),
                        title = titleText,
                    ) {
                        if (state is SettingWidgetState.Connected ||
                            state is SettingWidgetState.ConnectedUnconfigured
                        ) {
                            CircleIconButton(
                                imageProvider = ImageProvider(R.drawable.arrow_back_24px),
                                contentDescription = context.getString(R.string.disconnect),
                                backgroundColor = null,
                                // Not sure why, but for some reason actions don't seem to work when the CircleIconButton
                                // is in the TitleBar. If I copy the button from here and put it somewhere else, it works in
                                // the other location, but not here. As a workaround, we can pass a function instead and
                                // directly call context.sendBroadcast. It's a very strange issue, so it's possible I'm
                                // doing something wrong.
                                onClick = { sendDisconnect(context) },
                            )
                        }
                    }
                }
            },
        ) {
            if (state == null) {
                Disconnected(context, emptyList())
            } else {
                when (state) {
                    is SettingWidgetState.Disconnected -> Disconnected(context, state.pairedDevices)

                    is SettingWidgetState.Connecting -> Connecting(context, state.deviceName)

                    is SettingWidgetState.ConnectedUnconfigured -> ConnectedUnconfigured(context)

                    is SettingWidgetState.Connected -> Connected(
                        context = context,
                        settings = state.settings,
                        isCompactLayout = isCompactLayout,
                    )
                }
            }
        }
    }
}

@Composable
private fun Disconnected(context: Context, pairedDevices: List<PairedDevice>) {
    LazyColumn {
        items(pairedDevices) { pairedDevice ->
            Column {
                Row(
                    modifier = GlanceModifier
                        .clickable(actionConnectToPairedDevice(context, pairedDevice.macAddress))
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                        .background(GlanceTheme.colors.surfaceVariant)
                        .cornerRadius(8.dp),
                ) {
                    val textStyle = TextStyle(
                        color = GlanceTheme.colors.onSurfaceVariant,
                    )
                    Text(translateDeviceModel(pairedDevice.model), style = textStyle)
                    Spacer(GlanceModifier.defaultWeight())
                    Text(pairedDevice.macAddress, style = textStyle)
                }
                Spacer(GlanceModifier.height(4.dp))
            }
        }
    }
}

@Composable
private fun Connecting(context: Context, deviceName: String) {
    Box(GlanceModifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text(context.getString(R.string.connecting_to, deviceName))
    }
}

@Composable
private fun ConnectedUnconfigured(context: Context) {
    val glanceId = LocalGlanceId.current
    val appWidgetId = GlanceAppWidgetManager(LocalContext.current).getAppWidgetId(glanceId)

    Box(GlanceModifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Button(
            text = context.getString(R.string.configure_widget),
            onClick = actionStartActivity(
                Intent(context, SettingWidgetConfigurationActivity::class.java).apply {
                    Intent.FLAG_ACTIVITY_SINGLE_TOP
                    setPackage(context.packageName)

                    addFlags(Intent.FLAG_ACTIVITY_NO_HISTORY)

                    putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId)
                },
            ),
        )
    }
}

@Composable
private fun Connected(context: Context, settings: List<Pair<String, Setting?>>, isCompactLayout: Boolean) {
    LazyColumn(modifier = GlanceModifier.fillMaxSize()) {
        items(settings.filter { it.second != null }) { (settingId, setting) ->
            Box(
                modifier = GlanceModifier.let {
                    if (!isCompactLayout) it.padding(bottom = 6.dp) else it
                },
            ) {
                ShowSetting(context, settingId, setting!!, isCompactLayout)
            }
        }
    }
}

@Composable
private fun ShowSetting(context: Context, settingId: String, setting: Setting, isCompactLayout: Boolean) {
    when (setting) {
        is Setting.Action -> {
            Button(
                translateSettingId(settingId),
                onClick = actionSetSettingValue(context, settingId, true.toValue()),
            )
        }

        is Setting.EqualizerSetting -> {
            val divisor = BigDecimal.ONE.scaleByPowerOfTen(setting.setting.fractionDigits.toInt())
            val scaledValues = setting.value.map { BigDecimal(it.toInt()).divide(divisor) }
            ReadOnlySettingValue(settingId, scaledValues.joinToString(separator = ", ", prefix = "[", postfix = "]"))
        }

        is Setting.I32RangeSetting -> {
            Row {
                Text(translateSettingId(settingId), style = defaultTextStyle())
                Text(setting.value.toString(), style = defaultTextStyle())
            }
        }

        is Setting.ImportStringSetting -> ReadOnlySettingValue(settingId, "")

        is Setting.InformationSetting -> ReadOnlySettingValue(settingId, setting.value)

        is Setting.SelectSetting -> Select(
            context,
            settingId,
            setting.setting,
            setting.value,
            isOptional = false,
            isCompactLayout = isCompactLayout,
        )

        is Setting.OptionalSelectSetting -> Select(
            context,
            settingId,
            setting.setting,
            setting.value,
            isOptional = true,
            isCompactLayout = isCompactLayout,
        )

        is Setting.PresetEqualizerProfileSelect -> Select(
            context,
            settingId,
            setting.select,
            setting.value,
            isOptional = true,
            isCompactLayout = isCompactLayout,
        )

        is Setting.ModifiableSelectSetting -> Select(
            context,
            settingId,
            setting.setting,
            setting.value,
            isOptional = true,
            isCompactLayout = isCompactLayout,
        )

        is Setting.MultiSelectSetting -> {
            val valueSet = setting.values.toHashSet()
            val values = setting.setting.options.mapIndexed { index, option ->
                if (valueSet.contains(option)) {
                    setting.setting.localizedOptions[index]
                } else {
                    null
                }
            }.filterNotNull().joinToString(", ")
            ReadOnlySettingValue(settingId, values)
        }

        is Setting.MultiSelectWithRemoveSetting -> {
            // option removal is intentionally not implemented here since the button would take up space
            val valueSet = setting.values.toHashSet()
            val values = setting.setting.options.mapIndexed { index, option ->
                if (valueSet.contains(option)) {
                    setting.setting.localizedOptions[index]
                } else {
                    null
                }
            }.filterNotNull().joinToString(", ")
            ReadOnlySettingValue(settingId, values)
        }

        is Setting.ToggleSetting -> {
            Row(GlanceModifier.fillMaxWidth()) {
                Text(translateSettingId(settingId), style = defaultTextStyle())
                Spacer(GlanceModifier.defaultWeight())
                Switch(
                    checked = setting.value,
                    onCheckedChange = actionSetSettingValue(context, settingId, (!setting.value).toValue()),
                )
                // The scroll bar can get in the way of the switch, so the spacer moves it out of the way
                if (!isCompactLayout) {
                    Spacer(GlanceModifier.width(8.dp))
                }
            }
        }

        is Setting.HueColorPicker -> {
            Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(translateSettingId(settingId), style = defaultTextStyle())
                Spacer(GlanceModifier.defaultWeight())
                Spacer(GlanceModifier.background(Color.hsv(setting.hue, 1f, 1f)).size(16.dp))
            }
        }

        is Setting.ColorPicker -> {
            Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(translateSettingId(settingId), style = defaultTextStyle())
                Spacer(GlanceModifier.defaultWeight())
                Spacer(
                    GlanceModifier.background(Color(setting.red, setting.green, setting.blue)).size(16.dp),
                )
            }
        }

        is Setting.TimeOfDay -> {
            Row(GlanceModifier.fillMaxWidth()) {
                Text(translateSettingId(settingId), style = defaultTextStyle())

                val formatter = DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT)
                Text(setting.getLocalTime().format(formatter), style = defaultTextStyle())
            }
        }
    }
}

@Composable
private fun Select(
    context: Context,
    settingId: String,
    setting: Select,
    value: String?,
    isOptional: Boolean,
    isCompactLayout: Boolean,
) {
    val size = LocalSize.current

    Column(GlanceModifier.fillMaxWidth()) {
        Text(translateSettingId(settingId), style = defaultTextStyle())
        if (size.width >= 80.dp * setting.options.size) {
            Row(GlanceModifier.fillMaxWidth()) {
                val buttonModifier = GlanceModifier.defaultWeight()
                if (isOptional) {
                    SelectableButton(
                        modifier = buttonModifier.clickable(
                            actionSetSettingValue(context, settingId, Value.OptionalStringValue(null)),
                        ),
                        text = context.getString(R.string.none),
                        isSelected = value == null,
                        isCompactLayout = isCompactLayout,
                    )
                }
                var sawFirst = isOptional
                setting.options.zip(setting.localizedOptions).forEach { (option, localizedOption) ->
                    if (sawFirst) {
                        Spacer(GlanceModifier.width(6.dp))
                    } else {
                        sawFirst = true
                    }
                    SelectableButton(
                        modifier = buttonModifier
                            .clickable(actionSetSettingValue(context, settingId, option.toValue())),
                        text = localizedOption,
                        isSelected = value == option,
                        isCompactLayout = isCompactLayout,
                    )
                }
            }
        } else {
            Column {
                if (isOptional) {
                    RadioButton(
                        text = context.getString(R.string.none),
                        style = defaultTextStyle(),
                        onClick = actionSetSettingValue(context, settingId, Value.OptionalStringValue(null)),
                        checked = value == null,
                    )
                }
                // Columns can have a maximum of 10 children, so chunk into groups of 10 to allow for up to 90 children
                // (not 100 since the preceding None button takes up 1 slot).
                // In the future, consider passing the LazyColumn context to this function so we can make all of the
                // select options lazy.
                setting.options.zip(setting.localizedOptions).chunked(10).forEach { chunk ->
                    Column {
                        chunk.forEach { (option, localizedOption) ->
                            RadioButton(
                                text = localizedOption,
                                style = defaultTextStyle(),
                                onClick = actionSetSettingValue(context, settingId, option.toValue()),
                                checked = value == option,
                            )
                        }
                    }
                }
            }
        }
    }
}

/**
 * Use GlanceModifier.clickable to specify the on click action
 */
@Composable
private fun SelectableButton(
    modifier: GlanceModifier = GlanceModifier,
    text: String,
    isSelected: Boolean,
    isCompactLayout: Boolean,
) {
    val backgroundColor =
        if (isSelected) GlanceTheme.colors.primary else GlanceTheme.colors.secondaryContainer
    val textStyle = if (isSelected) {
        TextStyle(color = GlanceTheme.colors.onPrimary, textAlign = TextAlign.Center)
    } else {
        TextStyle(color = GlanceTheme.colors.onSecondaryContainer, textAlign = TextAlign.Center)
    }
    Box(
        // Minimal horizontal padding to reduce the likelihood of truncation due to text wrapping
        modifier = modifier
            .padding(horizontal = 2.dp, vertical = if (isCompactLayout) 4.dp else 8.dp)
            .cornerRadius(4.dp)
            .background(backgroundColor),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, style = textStyle, maxLines = 1)
    }
}

@Composable
private fun ReadOnlySettingValue(settingId: String, value: String) {
    Row(GlanceModifier.fillMaxWidth()) {
        Text(
            modifier = GlanceModifier.defaultWeight(),
            text = translateSettingId(settingId),
            style = defaultTextStyle(),
        )
        Spacer(GlanceModifier.width(4.dp))
        Text(modifier = GlanceModifier.defaultWeight(), text = value, style = defaultTextStyle())
    }
}

@Composable
private fun defaultTextStyle(): TextStyle = TextStyle(color = GlanceTheme.colors.onSurface)

private fun actionConnectToPairedDevice(context: Context, macAddress: String): Action = actionStartService(
    Intent(context, DeviceService::class.java).apply {
        putExtra(DeviceService.INTENT_EXTRA_MAC_ADDRESS, macAddress)
    },
    isForegroundService = true,
)

private fun sendDisconnect(context: Context) {
    context.sendBroadcast(
        Intent().apply {
            `package` = context.packageName
            action = DeviceService.ACTION_DISCONNECT
        },
    )
}

private fun actionSetSettingValue(context: Context, settingId: String, value: Value): Action = actionSendBroadcast(
    Intent().apply {
        `package` = context.packageName
        action = DeviceService.ACTION_SET_SETTING_VALUE
        putExtra(DeviceService.INTENT_EXTRA_SETTING_ID, settingId)
        putExtra(DeviceService.INTENT_EXTRA_SETTING_VALUE, value)
    },
)
