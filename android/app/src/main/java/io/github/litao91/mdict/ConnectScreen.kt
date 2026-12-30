package io.github.litao91.mdict

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun ConnectScreen(state: ReaderState, model: ReaderModel) {
    val focus = LocalFocusManager.current
    var endpoint by rememberSaveable(state.remembered) { mutableStateOf(state.endpoint) }
    // Do not let the token enter Android's saved instance state.
    var token by remember { mutableStateOf("") }
    var reveal by remember { mutableStateOf(false) }
    var persist by rememberSaveable { mutableStateOf(true) }
    val canConnect = !state.connecting && endpoint.isNotBlank() && token.isNotBlank()
    fun submit() {
        if (!canConnect) return
        focus.clearFocus()
        reveal = false
        model.connect(endpoint, token, persist)
    }

    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        val height = maxHeight
        Column(
            Modifier.widthIn(max = 480.dp).fillMaxWidth().verticalScroll(rememberScrollState())
                .heightIn(min = height).padding(horizontal = 24.dp, vertical = 28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Logo(68.dp)
            Spacer(Modifier.height(16.dp))
            Text("MDict", fontSize = 32.sp, fontWeight = FontWeight.Bold, letterSpacing = (-.7).sp)
            Spacer(Modifier.height(6.dp))
            Text(if (state.remembered) state.endpoint else "Connect to your dictionary server",
                color = tones.onSurfaceVariant, fontSize = 16.sp, textAlign = TextAlign.Center)
            Spacer(Modifier.height(26.dp))

            if (!state.remembered) {
                val fieldColors = OutlinedTextFieldDefaults.colors(
                    unfocusedContainerColor = tones.surface, focusedContainerColor = tones.surface,
                    unfocusedBorderColor = tones.outline, unfocusedLabelColor = tones.onSurfaceVariant
                )
                OutlinedTextField(
                    value = endpoint, onValueChange = { endpoint = it },
                    label = { Text("Server address") }, leadingIcon = { Glyph(Symbol.Globe) },
                    singleLine = true, enabled = !state.connecting, shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth(), colors = fieldColors,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Next),
                    keyboardActions = KeyboardActions(onNext = { focus.moveFocus(FocusDirection.Down) })
                )
                Spacer(Modifier.height(16.dp))
                OutlinedTextField(
                    value = token, onValueChange = { token = it.take(1024) },
                    label = { Text("Access token") }, placeholder = { Text("Paste your CLI token") },
                    leadingIcon = { Glyph(Symbol.Key) },
                    trailingIcon = {
                        IconButton({ reveal = !reveal }) {
                            Glyph(if (reveal) Symbol.EyeOff else Symbol.Eye,
                                if (reveal) "Hide token" else "Show token")
                        }
                    },
                    visualTransformation = if (reveal) VisualTransformation.None else PasswordVisualTransformation(),
                    singleLine = true, enabled = !state.connecting, shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth(), colors = fieldColors,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { submit() })
                )
                Spacer(Modifier.height(8.dp))
                Row(Modifier.fillMaxWidth().toggleable(
                    value = persist, enabled = !state.connecting, role = Role.Checkbox,
                    onValueChange = { persist = it }
                ).heightIn(min = 52.dp), verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(checked = persist, onCheckedChange = null)
                    Spacer(Modifier.width(10.dp))
                    Text("Remember token on this device", fontSize = 15.sp)
                }
                if (endpoint.trim().startsWith("http://", ignoreCase = true)) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Glyph(Symbol.Info, size = 17.dp, color = tones.onSurfaceVariant)
                        Spacer(Modifier.width(8.dp))
                        Text("HTTP sends the token without encryption.", fontSize = 13.sp,
                            lineHeight = 18.sp, color = tones.onSurfaceVariant)
                    }
                }
            }
            state.connectionError?.let {
                Text(it, color = tones.error, fontSize = 14.sp,
                    modifier = Modifier.fillMaxWidth().padding(top = 14.dp))
            }
            Spacer(Modifier.height(24.dp))
            Button(
                onClick = { if (state.remembered) model.reconnect() else submit() },
                enabled = if (state.remembered) !state.connecting else canConnect,
                modifier = Modifier.fillMaxWidth().height(54.dp), shape = RoundedCornerShape(15.dp)
            ) {
                if (state.connecting) {
                    CircularProgressIndicator(Modifier.size(19.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(10.dp))
                }
                Text(if (state.connecting) "Connecting…" else if (state.remembered) "Retry" else "Connect",
                    fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
            }
            if (state.remembered) {
                TextButton(onClick = { model.disconnect() }) { Text("Forget token and change server") }
            }
        }
    }
}
