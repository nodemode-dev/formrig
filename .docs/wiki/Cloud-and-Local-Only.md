# Cloud and Local only

## Local only

Local only is a preference, on by default. While it is on, FormRig makes no network call of its own: no cloud rigging, no model downloads, no add-on installs, no Rhubarb release lookup. Anything but an explicit off counts as on.

Every outbound path goes through one rule in the service (`backend/app/core/outbound.py`). It refuses with a message that the window shows, and the header chip in the AI rigging panel opens Preferences, AI Models. Turn Local only off in Preferences, AI Models, when you want to install an add-on or a model, or use a cloud service. Nothing is sent anywhere otherwise, and there is no telemetry.

The window's own pages come from 127.0.0.1 or localhost only. Vite binds no external interface and uvicorn binds 127.0.0.1.

## Cloud services

Tripo, Meshy and Anything World can rig a mesh in the cloud. They need your own account key and Local only off. The mesh is uploaded to the vendor and the vendor's rigged GLB comes back as a candidate (see [AI models](AI-Models)). Read each vendor's terms before you upload a character. Cancel stops FormRig polling; none of the three vendors documents a cancel call, so a job may still finish and bill.

Add a key with Add key in the AI rigging panel or in Preferences, AI Models, Keys. A key is 8 to 512 characters without whitespace. Test makes one cheap authenticated read (account balance for Tripo, a one-item rig list for Meshy, a user query for Anything World) and is refused while Local only is on.

## Where keys are kept

Keys go to the system password store through the `keyring` package (MIT): the macOS Keychain, Windows Credential Manager, or the Secret Service on Linux. Where no store exists, for example a headless Linux session, FormRig keeps the key in `<data>/keys/<provider>.key`, readable only by your account (mode 0600 in a 0700 folder), and the status says so: "No system password store is available here, so keys are kept in a plain file in the formrig data folder, readable only by your account." If a store appears later, a key found in a file is moved into it on first read and the file removed after a read-back. A store that fails leaves the key in the file, so a key is not lost.

Keys are never stored in a project, never shown again (the status reports only whether a key is set), and never written to a log. A cloud adapter gets its key in an environment variable for the duration of the job, never in a command line.

Environment variable `FORMRIG_CLOUD_BASE_<ID>` overrides a provider's base address (for a test server or a proxy). It cannot be set through the window, so a page cannot redirect a key.

## Downloads

Model code and weights are fetched by pinned commit and by sha256 when the manifest has one; when it does not, the first download's hash is recorded (trust on first use). Models run with offline environment variables, so they cannot fetch more on their own. Add-on archives from Rhubarb are accepted only from the project's release URLs.
