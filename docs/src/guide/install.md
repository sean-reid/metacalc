# Installing

Plug the calculator into your computer, then run this in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/sean-reid/metacalc/main/scripts/install.sh | sh
```

The script finds the latest release and downloads the app (`metacalc.8xk`), a small sender for your computer called `mcsend`, and a `SHA256SUMS` file. It checks both downloads against the sums, then runs `mcsend`, which sends the app over USB and prints its progress. Unless you set `METACALC_TOOLS` (see [Keeping the tools](#keeping-the-tools)), it writes only to a temporary directory and removes it when it finishes. It never uses `sudo`. It runs on macOS (Apple silicon and Intel) and on Linux (x86_64). There is no `mcsend` for Windows. `mcsend` needs nothing installed beyond the system itself: it carries its own USB library.

## What you need

- A TI-84 Plus Silver Edition, turned on. The plain TI-84 Plus has 480 KB of flash for apps and data in all, which is too little for the newest app.
- At least 544 KB of free flash, which is enough for every version so far. `mcsend` prints it as "KB flash free" when it connects, and the calculator shows it as ARC FREE on the Mem Mgmt/Del screen of the memory menu. If it is short, delete apps or archived variables there.
- A USB cable from the calculator's own USB port to your computer.
- TI Connect CE quit. While it is open it holds the USB device, and `mcsend` says the calculator is busy.
- About three minutes. The app is large and the calculator takes a while to accept it.

## Starting the app

After "app sent", `mcsend` still asks the calculator to confirm it, which can take a minute. Leave the cable in until the last line, which starts with "sent metacalc". If that line also says "not confirmed", the app may not have arrived: send it again if it is missing from the `APPS` menu. Press `APPS` on the calculator and choose metacalc. [Getting started](getting-started.md) goes on from there.

The guide on this site follows the newest app, which can be ahead of the release you install. A screen or a key here may be missing from your copy until the next release.

## If access is denied on Linux

`mcsend` needs permission to open the USB device. If it says access was denied, give your user that permission with a udev rule for USB vendor `0451`, then unplug and replug the cable:

```sh
echo 'SUBSYSTEM=="usb", ATTR{idVendor}=="0451", TAG+="uaccess"' | sudo tee /etc/udev/rules.d/70-ti-calculator.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Do not pipe the installer into `sudo sh`. If you would rather not add a rule, use the manual route below and run only `mcsend` with `sudo`.

## If the app is already installed

The calculator refuses an app whose name is already on it, and `mcsend` says so. Delete the old copy first. Press `2nd` `+` for the memory menu, choose Mem Mgmt/Del, then Apps, select metacalc, and press `Del`. Then run the command again.

## Pinning a version

Set `METACALC_VERSION` to a release tag to install that release instead of the latest:

```sh
curl -fsSL https://raw.githubusercontent.com/sean-reid/metacalc/main/scripts/install.sh | METACALC_VERSION=v0.1.0 sh
```

## Keeping the tools

The installer deletes `mcsend` when it finishes. To keep it, and to get `mcexport` for the proofs you save, set `METACALC_TOOLS` to a folder:

```sh
curl -fsSL https://raw.githubusercontent.com/sean-reid/metacalc/main/scripts/install.sh | METACALC_TOOLS=~/metacalc sh
```

The script downloads `mcexport` as well and checks it against the sums before it sends anything. Once the app is on the calculator, it copies `mcsend`, `mcexport`, `ring.mclib`, `ring.mm` and the licence files into the folder, and makes the folder if it is missing. The library it keeps is the one in the app you just sent. It replaces files of those names and leaves everything else in the folder alone. Give the tools a folder of their own, because `mcexport` refuses to guess when its folder holds more than one `.mclib`. The licence files of `mcsend` go in `mcsend-licence`. If the send fails, it keeps nothing.

It ends by saying where the tools are. If that folder is not on your PATH, it prints the line to add to your shell profile:

```sh
export PATH="$HOME/metacalc:$PATH"
```

Releases from before `mcexport` shipped have no tools to keep. The script stops before sending and says so.

## Installing by hand

Open the [latest release](https://github.com/sean-reid/metacalc/releases/latest) and download three files: `metacalc.8xk`, `SHA256SUMS`, and the `mcsend` archive for your system, named `mcsend-<tag>-<os>-<arch>.tar.gz`. Check them against the sums:

```sh
grep -e ' metacalc.8xk$' -e ' mcsend-.*-macos-arm64.tar.gz$' SHA256SUMS | shasum -a 256 -c
```

Change `macos-arm64` to `macos-x86_64` or `linux-x86_64` to match the archive you downloaded. On Linux, use `sha256sum -c` in place of `shasum -a 256 -c`. Every line must say OK. Then unpack the archive:

```sh
tar -xzf mcsend-*.tar.gz
```

On macOS, a browser marks what it downloads, and macOS may refuse to open `mcsend` because it is not signed with an Apple developer account. Remove the mark:

```sh
xattr -dr com.apple.quarantine mcsend-*/
```

Then send the app:

```sh
./mcsend-*/mcsend metacalc.8xk
```

On Linux, if access is denied, run the last command with `sudo`.

`mcsend --help` lists its options. The archive also holds the licence files. `mcsend` links libusb statically under the LGPL-2.1, and the `NOTICE` file says where to get the source.
