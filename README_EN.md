![Total downloads](https://img.shields.io/github/downloads/o-daneel/Lunii.QT/total?label=Total%20Downloads)
[![Lunii v3.1.4](https://img.shields.io/github/downloads/o-daneel/Lunii.QT/v3.1.4/total?label=Lunii%20v3.1.4)](https://github.com/o-daneel/Lunii.QT/releases/tag/v3.1.4)
[![Lunii v3.0.0](https://img.shields.io/github/downloads/o-daneel/Lunii.QT/v3.0.0/total?label=Lunii%20v3.0.0)](https://github.com/o-daneel/Lunii.QT/releases/tag/v3.0.0)
[![Lunii v2.7.6](https://img.shields.io/github/downloads/o-daneel/Lunii.QT/v2.7.6/total?label=Lunii%20v2.7.6)](https://github.com/o-daneel/Lunii.QT/releases/tag/v2.7.6)

:fr: [README en français](README.md) :fr:

> ℹ️ **This repository is a fork** of [Lunii.QT](https://github.com/o-daneel/Lunii.QT), the original project by o-daneel. The app has been rewritten in Rust with a Slint UI, and extended (MP3 albums, podcasts…). Thanks to o-daneel and the contributors of the original project.

# Lunii
An app (Rust, Slint UI) to manage <u>Lunii</u> and <u>Flam</u> Storytellers, including **reorder** / **import** / **export** / **hide** / **firmware download**   
for Windows 11 / MacOs (11 BigSur => 26 Tahoe) / Linux   
(compatible with STUdio archive, **with** transcoding)

> **FAQ :** Please refer to already asked questions on [Discussions](https://github.com/o-daneel/Lunii.QT/discussions) section, or refer to revelant [Issues](https://github.com/o-daneel/Lunii.QT/issues?q=is%3Aissue%20label%3A%22good%20first%20issue%22)

# Breaking news
* 😎 **Flam support** 😎  
The application now allows importing Lunii stories onto your Flam, provided it is running firmware v2.x.x.  
   > **Warning:** the Flam is VERY slow over USB. Please be patient. (around 4min for 80MB)

* 😎 **Lunii v3 & Firmware 3.2.x** 😎  
Lunii has been updated to support the latest firmware (3.2.2 and later). Thanks to a longer analysis (I should have spent 10 more minutes at the first sight to connect neurons), **a stable** and **VERY simple** workaround has been found.  
Forget about all previous .md and firmware recommendations.
   > **Reminder:** Keep your v3 Firmware files safe (you can always downgrade) and keep away from automatic upgrades

### Hardware supported:
* **v1, v2**  (full Support)
* **v3**  (v6 and v7 md files supported 💪🏻, personal backup only)  
* **Flam** (full Support, personal backup only)

### Limitations
* Application <u>no longer</u> allows Lunii Official stories to be exported (due to piracy)  
  Flam devices <u>can</u> back up and restore their stories, but they will only work on the original device.

### Table of contents
<!-- TOC -->
- [Lunii](#lunii)
  - [User Interface](#user-interface)
    - [Main window](#main-window)
    - [Night mode](#night-mode)
  - [Podcasts](#podcasts)
    - [Search and follow a podcast](#search-and-follow-a-podcast)
    - [Add episodes to the device](#add-episodes-to-the-device)
    - [Remove episodes](#remove-episodes)
    - [Unfollow a podcast](#unfollow-a-podcast)
    - [A few podcast ideas](#a-few-podcast-ideas)
  - [Shortcuts](#shortcuts)
  - [Features](#features)
  - [Audio Transcoding](#audio-transcoding)
  - [Firmware upgrade](#firmware-upgrade)
  - [Supported archive formats](#supported-archive-formats)
    - [for Lunii](#for-lunii)
    - [for Flam](#for-flam)
  - [Building](#building)
    - [Prepare env](#prepare-env)
    - [Build UI files](#build-ui-files)
    - [Build Translation files](#build-translation-files)
    - [Build resource files](#build-resource-files)
    - [Run](#run)
    - [Build GUI executable](#build-gui-executable)
  - [Tricks](#tricks)
    - [macOS - Application Authorization](#macos---application-authorization)
    - [Third Party story metadata](#third-party-story-metadata)
    - [Cache management](#cache-management)
    - [Proxy and corporate networks](#proxy-and-corporate-networks)
    - [Linux missing dependencies](#linux-missing-dependencies)
    - [v3 export](#v3-export)
    - [ICO creation](#ico-creation)
  - [Credits](#credits)
- [Links / Similar repos](#links--similar-repos)
<!-- TOC -->


## User Interface

<img src="./res/screenshot_about.png" width="450"><br>  
  
<img src="./res/screenshot_main.png" width="600"><br>    
<img src="./res/screenshot_nm_off.png" width="300"><img src="./res/screenshot_nm_on.png" width="300"><br>  
<img src="./res/screenshot_debug.png" width="600"> 

### Main window

<img src="./res/screenshot_interface.png" width="600">  

1. The **menu bar**. It will notify you when an update is available  
   (just get it with Menu About/Update to v2.X.X)  
   **File / Refresh official DB** updates the list of stories and related information from the official Lunii Store. Use it when some official stories are not recognized.
2. The **Stories** and **Podcasts** views.  
   The connected Lunii/Flam is chosen in the **Device** menu, which also runs the detection again (Refresh connected devices). A storyteller plugged in while the application is running is detected by itself, and opened if none is; unplugged, it is removed. Its location and technical details are in File / Device information, or a click on the status bar. The **Night mode** settings ([here](#night-mode)) are in Device / Night mode settings, on a Lunii that supports it (not on Flam).
3. The **Eject** button (also Device / Eject, `Ctrl+E`) unmounts the Lunii/Flam safely: it can then be unplugged.
4. The **list of your stories** with their duration. The **View** menu also shows their size, night mode (NM), Database (DB) origin and UUID, hidden by default.  
   The UUID: This unique identifier allows you to associate stories with their folder on the Lunii, thanks to the last eight characters that make up the name of the folder associated with that story.

   * **DB** stands for **Database**. This application supports two different databases
     - **O** - Lunii **O**fficial Database  
        _(all metadata are fed from Lunii servers)_
     - **T** - **T**hirdparty Database, also known as Unofficial or Custom Stories  
        _(Those metadata can't be fetched. They are completed upon story import)_

5. The **NM** column (☾) indicates that **the story supports Night Mode**. Hidden by default, it is shown by View / Show night mode (NM), on a Lunii that supports it. You can force this status from the context menu.

6. **Hidden stories** (the greyed-out entries in the list).  
   This feature can be activated via the context menu on a story.  
   It has two uses:  
   1. Hide certain stories to prevent the child from spending too much time choosing a story at night. This avoids having to delete and copy them again later.  
   2. Prevent the deletion of unofficial stories during synchronization with the Luniistore application. Hidden stories are still physically present on the device, but will not be visible to Luniistore. Don't forget to "hide" your stories before clicking "synchronize"!

7. The **status bar**, you'll find 
   * your SNU (serial number)
   * the firmware version of your Lunii/Flam
   * the available space  
   * the number of stories it contains

### Night mode
<img src="./res/screenshot_nm_off.png" width="300"><img src="./res/screenshot_nm_on.png" width="300">  

## Podcasts

The **Podcasts** view (button at the top of the window, or Stories / Import a podcast, `Ctrl+P`) puts the episodes of a podcast on your Lunii/Flam. On the left, the followed podcasts; on the right, the episodes of the selected one.

### Search and follow a podcast
1. Click **+** above **Followed podcasts**. The **Add a podcast** dialog opens.
2. Type in the field, then Enter or **Search**:
   * the podcast **name**: it is searched in the Apple Podcasts catalog. Click the right result.  
     Greyed results ("feed not public") cannot be loaded this way: paste the address of the podcast page instead;
   * or its **address**: RSS feed, web page of the podcast (for instance a series on radiofrance.fr) or Apple Podcasts link.  
     RSS feeds do not always list all the episodes: the application completes the feed with the episodes listed on the podcast page, when it finds them.
3. The podcast is loaded and checked (title, number of episodes), then click **Follow**.

The followed podcasts are reloaded in the background each time the view is opened. Under each of them, a line shows how many of its episodes are **on the device**, and how many it has in all. The **↻** button reloads the selected podcast; under its title, the address of its web page opens with a click (right click: copy it).  
A podcast whose album is on the connected device is followed automatically (album imported from another computer).

### Add episodes to the device
1. Choose the podcast on the left.
2. Choose the import mode, **Import as:** (at the bottom, next to the **Import** button)
   * **an album** (default): a single story, one episode per track in chronological order, with a menu to choose the episode. If the album is already on the device, the chosen episodes are **appended** to it;
   * **one story per episode**: each episode shows up as a story of its own in the device list.
3. Check the episodes you want with their box (**to import**); a click elsewhere on the row only selects it. With the keyboard, the arrows, Page Up/Down and Home/End move the selection, **Space** checks or unchecks the selected episode. The **Filter the episodes by title** field shows only those whose title contains the text typed. The **All** / **None** buttons check or uncheck the episodes shown; clicking a column header sorts the list (title, duration, publication date, on the device).
4. Click **Import (n)**. The log shows the progress.

The episodes already on the device are checked in the **On the device** column. Episodes that are not MP3 are converted, and the Stories / **Normalize volume (albums, podcasts)** option brings all the tracks to the same loudness.

### Remove episodes
In the episode list, **uncheck** the box of an episode that is on the device: it becomes **to remove**. The button turns into **Remove (n)**, or **Import (n) and remove (m)** if episodes are checked too. A confirmation lists the episodes before removing them.  
In an album, only the episodes whose track is recognized can be removed; the others stay greyed.

### Unfollow a podcast
Select it, then click **Unfollow**. If its album, or episodes imported as stories, are on the device, the application asks what to do with them:
* **Keep on the device**: the podcast leaves the list, its episodes stay on the Lunii/Flam (but the album is no longer updated);
* **Remove from the device**: the album or the stories of the podcast are removed too.

### A few podcast ideas
Podcasts for children (in French) that load well in the application. Paste their address in **Add a podcast**, or search for their name.

France Inter series, the ones heard on its radio for children **Mon petit France Inter**:
* [Une histoire et… Oli](https://www.radiofrance.fr/franceinter/podcasts/une-histoire-et-oli): bedtime stories read by their authors, for 5-7 year olds;
* [Bestioles](https://www.radiofrance.fr/franceinter/podcasts/bestioles): animals, with the French Natural History Museum, for 5-8 year olds;
* [Les Odyssées](https://www.radiofrance.fr/franceinter/podcasts/les-odyssees): the great adventures of History, for 7-12 year olds;
* [Les P'tits Bateaux](https://www.radiofrance.fr/franceinter/podcasts/les-p-tits-bateaux): children's questions, answered by specialists;
* [Les aventures du professeur Caillou](https://www.radiofrance.fr/franceinter/podcasts/les-aventures-du-professeur-caillou): two geologists discover the metals of everyday life.

And also:
* [Salut l'info !](https://www.radiofrance.fr/franceinfo/podcasts/salut-l-info) (franceinfo): the news explained to children;
* [Encore une histoire](https://feeds.acast.com/public/shows/670d1795df4dd6f896655670): hundreds of stories for children.

> Podcasts are usually meant for private listening: do not redistribute the files.

## Shortcuts

| Keys           | Actions                          |
|----------------|----------------------------------|
| `Ctrl+Up`      | Move the selected item(s) Top    |
| `Alt+Up`       | Move the selected item(s) Up     |
| `Alt+Down`     | Move the selected item(s) Down   |
| `Ctrl+Down`    | Move the selected item(s) Bottom |
|                |                                  |
| `Ctrl+I`       | Import new story                 |
| `Ctrl+P`       | Add a podcast (Podcasts view)    |
| `Ctrl+S`       | Export the selection             |
| `Ctrl+Shift+S` | Export all the stories           |
| `Ctrl+H`       | Hide/Show selected stories       |
| `Ctrl+N`       | Force NightMode on stories       |
| `Delete`       | Remove the selected item(s)      |
|                |                                  |
| `Ctrl+L`       | Open debug log window            |
| `Ctrl+Q`       | Exit the application             |
| `F1`           | About the app                    |
| `F5`           | Refresh devices                  |
| `Ctrl+E`       | Eject the storyteller            |
| `Escape`       | Cancel the current task          |
| `F10`          | All the commands (palette)       |
| `Alt` + letter | Commands of a menu: `F` File, `D` Device, `S` Stories, `V` View, `H` Help |
| `Menu`         | All the commands, from the list  |

With the keyboard, `Tab` moves from one element to the next (Stories / Podcasts switch, lists, buttons); in a list, the arrows, `Page Up/Down` and `Home`/`End` move the selection. The elements of the interface are named for screen readers (Orca, NVDA, VoiceOver). As the menus are not read by screen readers, `F10` (or the `Menu` key) opens the list of all their commands: arrows to choose, `Enter` to run. `Alt` and the letter of a menu open it at the commands of that menu.

## Features
* Automatic **Update** detection
* **Import** / **Export** / **Remove** stories
* Support **STUdio** archive formats, and **import STUdio database**
* **Reorganize** the stories in the order you want
* **Hide** stories  
  In order to avoid stories to get removed by Luniistore PC Synchronization, you can temporary hide them (all files ares kept on device), sync, and revert hide.
* **Lost Stories**  
  Three tools are offered to manage "crashed" stories on your device.   
 ![](./res/screenshot_lost.png)
  You can :
  * List them  
  _(app will try to fix broken stories, in particular auth files on v1/v2)_
  * Recover them (if they are complete)
  * Remove them (**be careful, files will be deleted**)  
* **Podcasts**: search and follow your podcasts, import their episodes as an album or as stories (refer [this section](#podcasts))
* **Get Firmware**  for your device (refer [this section](#firmware-upgrade))

## Audio Transcoding
Some third-party stories use non MP3 files (OGG, WAV, M4A…) or stereo MP3 files. Lunii can't play them as they are: the application converts them to mono 44.1 kHz MP3 during the import.

This conversion is built into the application: **nothing to install** (FFMPEG is no longer needed). It reads MP3, AAC/M4A, OGG Vorbis, Opus, FLAC and WAV.

## Firmware upgrade

Lunii allows you to backup the latest firmware version available from Lunii servers. With your firmware backed up, you can manually install it on your device without connecting to LuniiStore (you will not lose your loaded unofficial stories). This procedure is **manual** and **experimental**, but so far no one has reported any issues.

**NOTE 1:** Remember to keep a backup of your firmware for Lunii v3 and FLAMs, in case a future update breaks the third-party stories workaround. <u>You will be able to downgrade.</u>  
**NOTE 2:** You cannot choose the firmware version. You'll only get the **latest available version** from Lunii servers.

### HowTo - Lunii
1. Firmware retrieval  
   1. Select a Lunii/Flam device
   2. Menu **Device/Get FW Update**
   3. You'll be prompted for login entry  
   <img src="./res/screenshot_login.png" width="170">  

   4. Enter your Luniistore credentials (they are not saved for security purpose).  
      You can verify this point here
      [`firmware_login` in lunii-gui/src/app/actions.rs](lunii-gui/src/app/actions.rs) and [`luniistore_get_authtoken` in lunii-core/src/firmware.rs](lunii-core/src/firmware.rs)  
      
   5. Pick a location where to save your firmware(s) (there are two for Lunii v1)

2. Installing the previously backed up firmware
   1. Copy it to the root dir of your device
   2. Rename it to `fa.bin` (and optionnally  `fu.bin` for Lunii v1)   
   ```
   - 
   |- .contents
   |- .md
   |- .pi
   |- fa.bin
   |- ... (other files)
   ```
   3. Power OFF, Power ON, Wait : **TADA**  
   (if you reconnect your lunii on your pc, the `fa.bin` should have been removed)


### HowTo - Flam
1. Firmware retrieval  
   1. Select a Flam device
   2. Menu **Device/Get FW Update**
   3. You'll be prompted for login entry  
   <img src="./res/screenshot_login.png" width="170">  

   4. Enter your Luniistore credentials (they are not saved for security purpose).  
      You can verify this point here
      [`firmware_login` in lunii-gui/src/app/actions.rs](lunii-gui/src/app/actions.rs) and [`luniistore_get_authtoken` in lunii-core/src/firmware.rs](lunii-core/src/firmware.rs)  
      
   5. Pick a location where to save your firmwares (`update-main.enc` and `update-comm.enc`)

2. Installing the previously backed up firmware
   1. Copy them to the root dir of your device   
   ```
   - 
   |- etc/
   |- str/
   |- .mdf
   |- update-main.enc
   |- update-comm.enc
   |- ... (other files)
   ```
   2. Create an empty file `cable_update_complete` in /tmp
   ```
   - 
   |- etc/
   |- str/
   |- .mdf
   |- update-main.enc
   |- update-comm.enc
   |- tmp/
   |- cable_update_complete
   |- ... (other files)
   ```
   3. Eject USB from Flam device (USB cable must be kept connected) and update process will start : **TADA**  
   (if you reconnect your flam on your pc, the `*.enc` should have been removed)

## Supported archive formats
### for Lunii
#### .plain.pk [TYPE_LUNII_PLAIN]
**Filename** :  `story_name.8B_UUID.plain.pk`  
**Ciphering** : None / Plain  
**Structure** :  

      _thumbnail.png
      _metadata.json
      uuid.bin
      ni
      li.plain
      ri.plain
      si.plain
      rf/000/XXYYXXYY.bmp
      sf/000/XXYYXXYY.mp3

#### .v1.pk / .v2.pk [TYPE_LUNII_V2_ZIP]
**Filename** :  
* `LONG_UUID.v2.pk`  
* `LONG_UUID.v2.pk`  
* `LONG_UUID.pk`  
  
**Ciphering** : Generic Key  
**Structure** :  

      00000000000000000000000000000000/ni
      00000000000000000000000000000000/li
      00000000000000000000000000000000/ri
      00000000000000000000000000000000/si
      00000000000000000000000000000000/rf/000/XXYYXXYY
      00000000000000000000000000000000/sf/000/XXYYXXYY

#### Alternate Lunii archive (ZIP / 7z) [TYPE_LUNII_V2_ZIP/TYPE_LUNII_V2_7Z]
**Filename** :  `AGE+] story_title DASHED_UUID.zip .7z`  
**Ciphering** : Generic Key  
**Structure** : (same as [.v1.pk / .v2.pk](#v1pk--v2pk))

      00000000-0000-0000-0000-000000000000/ni
      00000000-0000-0000-0000-000000000000/li
      00000000-0000-0000-0000-000000000000/ri
      00000000-0000-0000-0000-000000000000/si
      00000000-0000-0000-0000-000000000000/rf/000/XXYYXXYY
      00000000-0000-0000-0000-000000000000/sf/000/XXYYXXYY

#### STUdio (ZIP / 7z) [TYPE_STUDIO_ZIP/TYPE_STUDIO_7Z]
**Filename** : `AGE+] story_title DASHED_UUID.zip .7z`  
**Ciphering** : None  

**Structure** :  

        assets/
        story.json
        thumbnail.png
      
### for Flam
**NOTE :** The Flam story format is still unknown. Only personal backup are supported.
#### Personnal backup (ZIP / 7z) [TYPE_FLAM_ZIP/TYPE_FLAM_7z]
**Filename** :  `story_name.8B_UUID.zip`  
**Ciphering** : Story Key (unknown)  
**Structure** :  

      00000000-0000-0000-0000-000000000000/info
      00000000-0000-0000-0000-000000000000/main.lsf
      00000000-0000-0000-0000-000000000000/version
      00000000-0000-0000-0000-000000000000/key
      00000000-0000-0000-0000-000000000000/img/*.lif
      00000000-0000-0000-0000-000000000000/img/script/*.lif
      00000000-0000-0000-0000-000000000000/script/*.lsf
      00000000-0000-0000-0000-000000000000/sounds/*.mp3
      00000000-0000-0000-0000-000000000000/sounds/*.mp3map

## Building

The application is written in Rust (UI made with [Slint](https://slint.dev)). The
development guide is [`CONTRIBUTING.md`](CONTRIBUTING.md) (in French), which documents
the prerequisites, the build, the checks to run before pushing, the useful
environment variables and the translation workflow.

It needs Rust, in the version set in [`mise.toml`](mise.toml).
[mise](https://github.com/jdx/mise) is optional: `mise install` installs that
version (with rustfmt and clippy); otherwise a Rust toolchain installed with
rustup is enough.

```bash
mise install            # optional
cargo build --release
./target/release/lunii
```

## Tricks

### macOS - Application Authorization
1. Double-click the file called `lunii`.
2. You should see an error message "`lunii` can’t be opened because it is from an unidentified developer".  
![](./res/macos_install_1.png)  
  Click "**OK**"
3. Go to System **Preferences** > **Security** and **Privacy** and click on the General tab.  
![](./res/macos_install_2.png)
4. At the bottom of the window you will see a message saying that `lunii` was blocked. Click "**Open Anyway**".   
   If you do not see this message in the General tab, double-click `lunii` again.  
   **NOTE :** You may have to click the "**unlock**" button and enter your password to be able to click "**Open Anyway**".
8. If you see another popup that says “`lunii` is from an unidentified developer. Are you sure you want to open it?”, click "**Open**". If you don’t get this popup, just go to the same file and double-click it again.    
![](./res/macos_install_3.png)
9. Finally, you'll be informed that `lunii` was downloaded from internet     
![](./res/macos_install_4.png)  
Click "**Open**", and you'll never get these messages in the future. 

### Third Party story metadata
You might have already loaded non-official stories to your device thanks to another app. When opening Lunii, this 
story will appear as `Unknown story (maybe a User created story)...`.   
You can easily fix that by :  
1. Importing STUdio DB with menu `File/Import STUdio DB`
2. Dropping the corresponding archive as you'll do for loading.  
Lunii will **only read the metadata** and add them locally, **skipping the rest** of the archive.


### Cache management
This application will download once for all the official story database and any request pictures to the application dedicated folder
* `$HOME/.lunii/official.db`
* `$HOME/.lunii/cache/*`

In case of any trouble, just remove this file and directory to force refresh

### Proxy and corporate networks
The application uses the proxy given by the `HTTPS_PROXY`, `HTTP_PROXY` or
`ALL_PROXY` environment variables (`NO_PROXY` for exceptions), for instance
`HTTPS_PROXY=http://user:password@proxy:8080`. Without them, on Windows, it
uses the system proxy.

Certificates are checked against the system store. Proxies that decrypt the
traffic (Netskope, Zscaler...) therefore work as soon as their root
certificate is installed there, which their agent normally does.
On Linux, `SSL_CERT_FILE` can point to another certificate file.

### Linux dependencies
The application only needs the graphics libraries of a standard desktop (X11 or
Wayland, xkbcommon, fontconfig), already present on common distributions. The
file dialogs go through `xdg-desktop-portal`. If they don't open, install
your desktop's portal (e.g. `xdg-desktop-portal-gtk` or
`xdg-desktop-portal-kde`).

To build the application, see the prerequisites in [`CONTRIBUTING.md`](CONTRIBUTING.md#prérequis) (in French).

### v3 export
In order to suport story export from Lunii v3 hardware, you must place your device keys in here :
```bash
%HOME%\.lunii\230230300XXXXX.keys
$HOME/.lunii/230230300XXXXX.keys
```
It is a binary file with 0x10 bytes for Key and 0x10 bytes for IV
### ICO creation
```bash
magick convert logo.png -define icon:auto-resize="256,128,96,64,48,32,16"  logo.ico
```

## Credits
Thanks to :
* **olup** for STUdio archive format 
* **sniperflo** for v1 support, MacOs support & debug 
* **McFlyPartages** for Linux debug and other contributions 

# Links / Similar repos
* [Lunii v3 - Reverse Engineering](https://github.com/o-daneel/Lunii_v3.RE)
* [Lunii CLI tool](https://github.com/o-daneel/Lunii.PACKS)
* [STUdio - Story Teller Unleashed](https://marian-m12l.github.io/studio-website/)
* [(GitHub) STUdio, Story Teller Unleashed](https://github.com/marian-m12l/studio)
* [Lunii Admin](https://github.com/olup/lunii-admin) (a GO implementation of a STUdio alternative)
* [Lunii Admin Web](https://github.com/olup/lunii-admin-web) (same as previous but from a browser)  
* Icon trick for workflow using **[rcedit](https://github.com/electron/rcedit)**
