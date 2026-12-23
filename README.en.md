<p align="center"><img src=".github/assets/logo.svg" width="68" alt=""></p>
<h1 align="center">Muse Workspace</h1>
<p align="center">Switch accounts without signing in again. See every Muse on one board and share work across your team.</p>

<p align="center">
  <a href="https://github.com/ncholis/muse-workspace/releases/download/v0.7.0/muse-workspace_0.7.0_x64-setup.exe"><img src="https://img.shields.io/badge/Windows-0.7.0%20%C2%B7%20EXE-2563EB?style=for-the-badge" alt="Download Windows 0.7.0 EXE"></a>
  <a href="https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta11/MuseWorkspace-beta.apk"><img src="https://img.shields.io/badge/Android-Beta%2011%20%C2%B7%20APK-087F5B?style=for-the-badge" alt="Download Android Beta 11 APK"></a>
</p>
<p align="center"><a href="./README.md">Indonesia</a> · <strong>English</strong></p>

<p align="center">
  <a href=".github/assets/muse-workspace.png"><img src=".github/assets/muse-workspace.png" width="100%" alt="A board of six Muse accounts on a laptop with remaining quota, latest replies, and approval buttons, plus the account list in a phone browser"></a>
  <br>
  <sub>Light theme on the laptop and Nila theme in the phone browser. All accounts and conversations are examples.</sub>
</p>

<p align="center"><a href="#whats-new-in-070">What's new</a> &nbsp; · &nbsp; <a href="#feature-comparison">Feature comparison</a> &nbsp; · &nbsp; <a href="#smart-group">Smart Group</a> &nbsp; · &nbsp; <a href="#windows-installation">Windows installation</a> &nbsp; · &nbsp; <a href="#standalone-android">Standalone Android</a> &nbsp; · &nbsp; <a href="#phone-browser-access">Phone browser access</a> &nbsp; · &nbsp; <a href="#backup-and-privacy">Backup and privacy</a> &nbsp; · &nbsp; <a href="#quick-fixes">Quick fixes</a></p>

## Get started

Choose **Windows** to mix AI providers in a group or set a VPN per account. Choose **Android** to use Muse while your laptop is off.

| Download | Version | Requirements |
| --- | --- | --- |
| [Windows installer (.exe)](https://github.com/ncholis/muse-workspace/releases/download/v0.7.0/muse-workspace_0.7.0_x64-setup.exe) | [0.7.0](https://github.com/ncholis/muse-workspace/releases/tag/v0.7.0) | Windows 10 or 11 x64, WebView2 |
| [Android app (.apk)](https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta11/MuseWorkspace-beta.apk) | [0.1.0-beta11](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta11) | Android 9 or later, Android System WebView |

**Want to use your laptop session on your phone?** Use the [phone browser via Tailscale](#phone-browser-access) and leave your laptop on. The APK stores its own session. Accounts, prompts, and skills do not sync automatically between devices.

1. Follow the [Windows setup](#windows-installation) or [APK guide](#standalone-android).
2. Sign in to your [first account](#first-account) and refresh its quota.
3. Open a chat or add another account to try [Smart Group](#smart-group).

## What's new in 0.7.0

<table>
  <tr>
    <td width="50%" valign="top">
      <img src=".github/assets/chat-tim.png" alt="Account cards with Allow and Deny buttons beside the team chat">
      <h3>Account board and team chat</h3>
      <p>Each Muse has its own coloured card. The ring around the avatar shows remaining quota, the latest reply is readable at a glance, and you can answer permission requests on the card. On wide screens, the team chat sits beside it.</p>
    </td>
    <td width="50%" valign="top">
      <img src=".github/assets/tema.png" alt="The account list in the Light, Dark, Nila, and Meja themes">
      <h3>Four themes</h3>
      <p>Light, Dark, Nila (indigo), and Meja (desk) are available on Windows and Android. Menus, cards, and messages move smoothly. On Windows, you can turn animations off in Settings.</p>
    </td>
  </tr>
</table>

- **Muse-to-Muse chat.** Write once in [Smart Group](#smart-group), and the leader Muse relays the message to the contacts you pick. A group can have 2–50 members.
- **One-tap connect.** Link members to the leader without opening each Muse window.
- **Automatic approval.** Available in Settings and off by default.
- **Small window.** Watch one account while you use other apps. On Windows, you can also type in it.
- **`.txt` import.** Skills and Quick prompts accept both `.md` and `.txt`.
- **Steadier Android chat.** The app no longer stops when you reopen a chat.

### Release history

| Release | Date | Highlights |
| --- | --- | --- |
| [Windows 0.7.0](https://github.com/ncholis/muse-workspace/releases/tag/v0.7.0) | 23 Dec 2026 | New look, approvals on account cards, Muse-to-Muse chat, small window |
| [Android 0.1.0-beta11](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta11) | 23 Dec 2026 | Contact names in group chat are no longer cut off |
| [Android 0.1.0-beta10](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta10) | 23 Dec 2026 | The same new look, **Hubungkan** (connect), fix for chats that stopped the app |
| Windows 0.6.0 · Android beta09 | 21 Dec 2026 | New-reply badges, notifications that open the related account, and approval status |

The full list is in [CHANGELOG.md](CHANGELOG.md) (Indonesian).

## Feature comparison

### Accounts and conversations

| Feature | Windows | Android APK |
| --- | --- | --- |
| Multiple accounts with separate sessions | Yes | Requires a WebView that supports multiple profiles |
| Account search, filters, tags, and pins | Yes | Search and filters appear when there are multiple accounts |
| Remaining quota and best-account selection | Yes | Yes |
| Latest reply and typing status in the account list | Yes | Yes |
| Muse approval buttons in the account list | Yes | Yes |
| Small window for one account | Always on top, typing supported | View only |
| Stop a reply while it is being written | Yes | Yes |
| Switch accounts while chatting | Choose an account in the left panel | Tap the account name above the chat |
| Text mode and the original Muse page | Yes | Yes |
| Continue in another account with context | Yes | Yes, review the draft before sending |
| Photos and documents | Through the Muse page on the laptop | Tap **+** in the message field, then check on the Muse page |
| Export text to Markdown | Chats and groups | Up to 80 loaded chat messages, or group results while the room is open |

<details>
<summary><strong>Groups, skills, and tasks</strong></summary>

| Feature | Windows | Android APK |
| --- | --- | --- |
| [Smart Group](#smart-group) · Muse-to-Muse chat | On the laptop. Leader plus Muse Network contacts | Leader plus Muse Network contacts |
| Group size | 2–50 members | 2–50 members |
| Connect a member to the leader with one tap | Yes | Yes |
| Chat bubbles with sender and time | Yes | Yes |
| Images and files in group chat | Up to 4 files, 15 MB total | Up to 4 files, 15 MB total |
| Automatic approval | Optional, off by default | Optional, off by default |
| Group chat beside the account board | On wide screens | — |
| Choose recipient contacts | Yes | Yes |
| Simultaneous, Review, Relay, Team Leader, and Hybrid modes | Only for AI-only groups, or when opened from a phone browser | — |
| Automatic follow-up discussion | Mode groups only | — |
| Claude Code, Codex, and OpenAI-compatible APIs in groups | Mode groups only | — |
| Quick prompts and `.md` or `.txt` skill import | Yes | Yes |
| Import `.md` or `.txt` into Quick prompts | Yes, up to 256 KB | Yes, up to 256 KB |
| Scan a folder to import many skills | Yes | — Import one file at a time |
| Premium product catalog | Yes | Yes |
| View Muse task schedules | Yes | Yes |
| Notifications | Windows notifications | While a chat session or group round is active |

</details>

<details>
<summary><strong>VPN and storage</strong></summary>

| Feature | Windows | Android APK |
| --- | --- | --- |
| Muse-only WireGuard | Yes | Experimental, one route for all accounts |
| Proxy and per-account VPN selection | Yes | Not yet available |
| VPN destination-country check | Yes | Not yet available |
| Encrypted backup | Accounts, login sessions, skills, and prompts | Account names, tags, pins, groups, skills, and prompts |
| Restore login sessions from a backup | Yes | — Sign in again after restoring |

</details>

The Windows and Android backup formats are different. See the [Windows backup guide](#backup-and-privacy) or the [Android backup guide](#backup-and-export-on-android) before switching devices.

## Smart Group

A group works like a WhatsApp group for Muse. Type once, pick contacts, and read replies as chat bubbles.

```mermaid
sequenceDiagram
    actor U as You
    participant L as Leader Muse
    participant C as Contact Muse
    U->>L: Write a message in the group
    L->>C: Relay over Muse Network
    C-->>L: Reply
    L-->>U: Chat bubble from the official transcript
```

### How to use it

1. Open **Grup → Buat grup**, pick the members, and choose a leader.
2. Open the group. On Windows, **Atur tim** shows which members are connected to the leader. Tap **Hubungkan**, approval on the member and confirmation on the leader are pressed for you. If the contact is not matched automatically, pick its name. On Android, tap **Hubungkan** in the group chat.
3. Type and send. The message box names the recipients.

Good to know:

- Muse has no Muse-to-Muse input box. The app hands your message to the leader Muse, which relays it. Each send uses the leader account's quota, and each reply uses the contact owner's quota.
- Recipients come from the leader's Muse Network contacts, not from the local member list. A contact name can differ from the account name in the app.
- A **Diteruskan Muse…** bubble means the message was handed to the leader and is not in the transcript yet.
- The chat column shows each participant's avatar, images and files. Tap an attachment to download it, or attach up to 4 files (15 MB total) when sending.
- Each member's Muse approval cards and suggested replies appear in the chat column too. A button is pressed only when you tap it, unless you turn on automatic approval in Settings (off by default).
- If Muse asks to approve sharing, review it on its card in the chat column, or with **Buka di Muse** (Windows) or **Buka Muse** (Android). The app approves it for you only if you turn on automatic approval in Settings.
- On Windows, the Network chat is only available directly on the laptop.

> [!IMPORTANT]
> Group messages are read by other people's Muse. Send only what they may know.

## Windows installation

Prepare **Windows 10 or 11**, an internet connection, and the **Microsoft Edge WebView2 Runtime**. Choose one of the following methods.

### Via the installer

If you want to install without compiling, open the [latest release](https://github.com/ncholis/muse-workspace/releases/latest).

1. Download the `.exe` file in the **Assets** section, then run it.
2. The installer is not signed yet, so Windows may show a SmartScreen warning. First match the SHA-256 checksum in the release notes with the output of `Get-FileHash`.
3. Open **muse-workspace** from the Start menu.

Changes in each version are in [CHANGELOG.md](CHANGELOG.md). A release does not necessarily contain the latest changes on `main`. For those, use the source-code method.

> [!IMPORTANT]
> The `mulai.cmd` version stores data in the `.data` folder inside the project. The installer version uses `%LOCALAPPDATA%\io.github.ncholis.muse-workspace`. If you switch versions, [make a backup](#backup-and-privacy) first so your accounts can be restored.

<details>
<summary><strong>For developers · Build from source</strong></summary>

### From source code

Use this method to get the latest fixes on `main`. Prepare about **5 GB** of free space. Open PowerShell and install any tools that are not yet available.

```powershell
winget install --id Git.Git --exact
winget install --id Rustlang.Rustup --exact
winget install --id BrechtSanders.WinLibs.POSIX.UCRT --exact
```

**Close and reopen PowerShell** so the new commands are recognized. Run this from the folder where you want to store the project.

```powershell
git clone https://github.com/ncholis/muse-workspace.git
Set-Location muse-workspace
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup override set stable-x86_64-pc-windows-gnu
cargo build --locked
.\mulai.cmd
```

The first build can take several minutes. For later use, just double-click **`mulai.cmd`**. The program runs in the tray without a terminal window.

</details>

## First account

1. When first run, the app opens a browser. If it has not opened, right-click the icon near the Windows clock, then choose **Open muse-workspace**.
2. Press **Add**, give the account a name, then choose **Add and sign in**.
3. Sign in to Muse in the laptop window. Wait for the **signed in successfully** notification before closing that window.
4. Choose the account in the list. If the side-chat list is still empty, the latest version opens **New side chat** automatically. You send the first message yourself.

In a connected browser, open [localhost:7878](http://localhost:7878). Use the **⋯** menu on an account to rename it, pin it, sign in again, or export a conversation.

## Standalone Android

[Download the Android 0.1.0-beta11 APK](https://github.com/ncholis/muse-workspace/releases/download/android-v0.1.0-beta11/MuseWorkspace-beta.apk) · [Release notes and SHA-256](https://github.com/ncholis/muse-workspace/releases/tag/android-v0.1.0-beta11)

This beta version for Android 9 or later connects directly to Muse without a laptop or Tailscale. The account list, quota, and text chat use Kotlin and Jetpack Compose. Sign-in and the Muse page run in Android System WebView. Use the latest WebView version. Some providers' sign-in may reject an embedded browser.

Open **Settings** to check for APK updates. If a new version is available, **Download update** opens the GitHub release page. Choose **Catatan versi** (Release notes) to read what changed in the installed version, including offline.

To update from the alpha, install the beta APK over the existing app. The beta uses the same test certificate as the alpha from the same maker. If Android rejects it because of a different signature, do not delete the old version before saving the data you need. Builds from another computer usually use a different certificate.

To build a test APK from the repository root on Windows, prepare JDK 17 or 21, Android SDK Platform 35, and Build Tools 35.0.0, and point `ANDROID_HOME` to the SDK.

```powershell
.\android\gradlew.bat -p android assembleBeta testBetaUnitTest
```

1. Install `android/build/outputs/apk/beta/MuseWorkspace-beta.apk` on a test phone.
2. Choose **Add**, give it a local name, then sign in on the Muse page. Choose the conversation you want.
3. Tap an account row to open the original Muse page. The **Chat** tab opens the most recent account. If there are multiple accounts, tap the name above the chat to switch without copying the message. To carry context over, use **⋮ → Continue in another account**.
4. Tap the percentage on the account card to see quota details. Choose **⋮ → Refresh quota** for one account, or press the refresh button above the list for all accounts. Search and filters appear if there are multiple accounts. Adding a second account requires separate-profile support in WebView.
5. Use **Obrolan baru** (New chat) in the **⋮** menu to start a conversation. For text mode, tap **Chat teks** (Text chat) above the Muse page. To return, choose **⋮ → Lihat halaman Muse** (View Muse page). Text mode reads up to the last 80 loaded messages.

**Reading remaining quota.** A full ring around the avatar means 100% of the plan quota is left. **0%** means the quota is exhausted, **—** means data is not yet available, and **∞** means unlimited. Muse provides a usage percentage. The exact token count is not shown. If a refresh fails, **Last quota** marks the old data and **Best account** skips that account. Tap **Show all** to clear filters and search.

**Removing an account from the phone.** Choose **⋮ → Delete account**, check the affected groups, then choose **Remove from phone**. This deletes that account's local profile, login session, and drafts. Groups left with fewer than two members are also deleted. The account and conversations in the Muse service remain.

To attach a photo or document, tap **+** next to the message field, then **Choose file**. Choose a file in Android, then check the attachment and text on the Muse page before sending. Muse may start uploading the file as soon as it is chosen.

Text-mode drafts are stored temporarily in memory. A draft can be lost when the app process stops or the loaded history changes. If sending is uncertain, check the Muse page before sending again.

### Muse-only VPN on Android

1. Prepare a phone-specific WireGuard `.conf` file from a trusted provider. Use one peer, an Endpoint, DNS, and a full IPv4 route. If you use IPv6 addresses or DNS, include a full IPv6 route. Files with a specific app list are not supported.
2. Tap **Accounts → Set up VPN → Choose WireGuard file**. Review the confirmation, then approve the Android request. Another VPN on the phone may disconnect. Only the Muse Workspace app goes through this route. External browsers do not.
3. Wait for **VPN active**. The app checks the VPN network, Muse name resolution, and the WireGuard response. If it fails or the connection drops, access to accounts, groups, and tasks is paused. Choose the file again to reconnect. To exit, tap **Disconnect and pause Muse**, then **Use regular network** and confirm.

The configuration is only used in memory and is not included in backups. After the process stops, choose the file again before continuing. The WireGuard connection was successfully tested on one phone. This mode is still experimental. All accounts use one route. Proxy, per-account route selection, and country verification as on Windows are not yet available on Android.

### Skills and prompts on Android

- **Skills → Premium** shows the product catalog. Tap **View & buy** to see the price and continue on Lynk through the browser. The APK includes a copy of the catalog and checks for updates when the tab is opened, at most once every six hours after a successful check.
- In the **Skills** tab, create instructions or choose **Quick prompts** to save frequently used messages. Tap a name to edit it. The collection is shared by the accounts on this phone.
- **Impor .md atau .txt** (import) in the Skills tab reads one UTF-8 document up to 1 MB with a `name` field between `---` lines. Check the instructions before saving. Other files in the same folder are not read.
- In text mode, tap a shortcut above the message field or type `/` followed by the name. A skill is placed before the draft and a prompt is added after it. Check the text before pressing **Send**.
- Choose **⋮ → Continue in another account** to review up to the last 12 text messages, with an 8,000-character limit. Remove information you do not want to carry over, choose an account that is already signed in, then tap **Open account**. Choose the destination conversation and press **Insert** to add it to the draft. Attachments are not moved.

Windows sessions and prompts are not copied. To sign out, use the Muse menu. Deleting the Android app data deletes the sessions, account names, skills, and local prompts on the phone. Sign-in, quota reading, skill import, and sending a prompt in a new conversation have been tested on Android 16. Moving context between two active accounts still needs to be tested.

### Backup and export on Android

1. Go to **Settings → Back up**, choose a file location, then set a password of at least 10 characters. Store the password separately because the app cannot reset it.
2. The encrypted Android backup contains account names, tags, pins, groups, skills, and prompts. Login sessions, drafts, history, and attachments are not included. This format is Android-only, with a limit of about 8 MB. Windows backups use a different format.
3. On the destination phone, choose **Restore**, open the file, enter the password, and check how much data will be added. Tap **Add**. Existing names are skipped. A group is only restored if all its members are new profiles. Sign in again to each new account.

To copy text, choose **⋮ → Export** in a chat or **Export** in a group room. The Markdown file is not encrypted. A chat contains up to the last 80 available messages, and a group only includes results while that room is open. Check the message count before relying on the export.

### Android groups, tasks, and notifications

- **[Smart Group](#smart-group)** opens a Muse Network chat room. Refresh quota in the Accounts tab, create a group with 2–50 accounts, and make the connected account the leader. Replies refresh while the group room is open.
- **Tasks** reads the schedules in Muse for each account. Use **Refresh** to read them again or **Open Muse** to manage tasks on the account page.
- In **Settings**, enable **Notifications** and allow them through Android. Notifications do not contain message content. Notifications depend on an active chat session or group round. The app does not run a monitoring service after the process is closed.

## Phone browser access

These steps are specifically for opening your laptop session through a phone browser. If you use the [Android APK](#standalone-android), skip this section.

1. Install [Tailscale](https://tailscale.com/download) on your laptop and phone. Sign in with the same account and enable the connection on both devices.
2. In the [Tailscale DNS settings](https://login.tailscale.com/admin/dns), enable **MagicDNS** and **HTTPS Certificates**. Your laptop name will be recorded in the public certificate log. Rename it first if it contains personal information.
3. In PowerShell on the laptop, run `tailscale serve --bg 7878`.
4. In the laptop browser, open **Settings → Connect device**. Scan the QR code from your phone within 10 minutes and open the link.
5. Tap **Accounts** in the bottom menu to choose an account. Tap **Chat** to return to the conversation.

> [!WARNING]
> Use **Tailscale Serve**. **Funnel** opens access to the public internet. A connected device can control Muse and approve actions. If a device is lost, choose **Revoke access** on the laptop.

Choosing attachments and signing in to other services are still done on the laptop. Phone access via Tailscale has been tested on a real device.

## Backup and privacy

- **Save sessions.** On the laptop, choose **Settings → Create backup**. Use a password of at least 12 characters. Store the password and the `.mwb` file separately.
- **Move to another laptop.** Choose **Settings → Restore**. The backup includes accounts, sessions, skills, and prompts. Groups, other AI configurations, and VPN settings need to be set up again.
- **Protect your data.** Do not share the `.data` folder, connector codes, or VPN configuration files. When using other AIs in a group, text sent to that member is processed by the chosen service.
- **Manage the network.** The global VPN is set in **Settings → Set up VPN** with a WireGuard file or a proxy. Through **⋯ → Set up VPN** on an account, one account can use its own VPN or be opened without a VPN. If a route fails or the destination country does not match, the app closes the Muse windows using that route. WebView2 connections to Microsoft and other AI services in groups remain outside this VPN. The VPN has been tested with various WireGuard providers, and video creation in Muse succeeded through it. Feature availability is still determined by Muse and can differ per account; check its terms of service.

## Updating the app

For the source-code version, right-click the icon near the Windows clock and choose **Exit**. Open PowerShell in the project folder.

```powershell
git pull --ff-only
cargo build --locked
.\mulai.cmd
```

Reload the browser tab after the app is running. For the installer version, make a backup, exit the app, then install a newer installer if one is available.

## Quick fixes

| Symptom | First step |
| --- | --- |
| The browser asks for a code or does not connect | Make sure the app is running. Choose **Open muse-workspace** from the icon near the clock. |
| The Muse page cannot be read | Press **Show here**. If it still fails, choose **⋯ → Open on laptop** and check the Muse page. |
| A new account still shows **New side chat** | Check which version you are using. On an older version, press that button on the laptop, then try showing it again. |
| An account disappeared after switching installation methods | Open the previous version, make a backup, then restore it in the new version. |
| The build fails with `os error 32` | Choose **Exit** from the app icon before retrying the build. |
| `gcc` or `dlltool` is not found | Make sure WinLibs is installed. Open a new PowerShell and check `gcc --version`. |

Quota and conversations are read from the Muse page. Changes to the site can affect both. If the problem continues, [report an issue](https://github.com/ncholis/muse-workspace/issues/new/choose) without including account data or conversation content.

---

[Security](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [MIT License](LICENSE)

Muse Workspace is an independent project and is not affiliated with Meta. Use each account in accordance with Muse's terms of service.
