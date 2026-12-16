# Cloud and Local only

## Local only

Local only is a preference, on by default. While it is on, FormRig makes no network call of its own: no cloud rigging, no model downloads, no add-on installs, no Rhubarb release lookup. Anything but an explicit off counts as on.

Every outbound path goes through one rule in the service (`backend/app/core/outbound.py`). It refuses with a message that the window shows, and the header chip in the AI rigging panel opens Preferences, AI Models. Turn Local only off in Preferences, AI Models, when you want to install an add-on or a model, or use a cloud service. Nothing is sent anywhere otherwise, and there is no telemetry.

The window's own pages come from 127.0.0.1 or localhost only. Vite binds no external interface and uvicorn binds 127.0.0.1.

## Cloud services

Tripo, Meshy and Anything World can rig a mesh in the cloud. They need your own account key and Local only off. The mesh is uploaded to the vendor and the vendor's rigged GLB comes back as a candidate (see [AI models](AI-Models)). Read each vendor's terms before you upload a character. Cancel stops FormRig polling; none of the three vendors documents a cancel call, so a job may still finish and bill.

Add a key with Add key in the AI rigging panel or in Preferences, AI Models, Keys. A key is 8 to 512 characters without whitespace. Test makes one cheap authenticated read (account balance for Tripo, a one-item rig list for Meshy, a user query for Anything World) and is refused while Local only is on.

## Where keys are kept

Keys go to the system password store through the `keyring` package (MIT) first, always: the macOS Keychain, Windows Credential Manager, or the Secret Service on Linux. Only where no store answers, for example a headless Linux session, FormRig seals the keys with AES-GCM in `[data]/secrets.sealed` (mode 0600), with the key that opens it kept apart in your config folder (`~/.config/formrig/secrets.key` on Linux), never beside it, and the status says so. A key saved in a plain `[data]/keys/[provider].key` file by an earlier FormRig is sealed the first time FormRig starts and the plain file removed. A key that cannot be opened is reported as such, never treated as missing, and nothing overwrites it. On Android the sealed file's key is held by the Android Keystore.

Keys are never stored in a project, never shown again (the status reports only whether a key is set), and never written to a log. A cloud adapter gets its key as the first line on its input for the duration of the job, never in its environment or command line. The same store keeps your language model providers' keys (Preferences, Providers).

Environment variable `FORMRIG_CLOUD_BASE_<ID>` overrides a provider's base address (for a test server or a proxy). It cannot be set through the window, so a page cannot redirect a key.

## Downloads

Model code and weights are fetched by pinned commit and by sha256 when the manifest has one; when it does not, the first download's hash is recorded (trust on first use). Models run with offline environment variables, so they cannot fetch more on their own. Add-on archives from Rhubarb are accepted only from the project's release URLs.
