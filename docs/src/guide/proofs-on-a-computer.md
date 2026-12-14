# Proofs on a computer

A proof you save lives on the calculator as a variable named MP and four hex digits. This page copies those variables to your computer with `mcsend` and turns one into a Metamath statement with `mcexport`.

The easy way is to let the installer keep the tools. Run it with `METACALC_TOOLS` set, as in [Keeping the tools](install.md#keeping-the-tools), and put that folder on your PATH. Then the commands below are plain `mcsend` and `mcexport`.

By hand, follow [Installing by hand](install.md#installing-by-hand) for `mcsend`, and again for `mcexport`, whose archive is named `mcexport-<tag>-<os>-<arch>.tar.gz`. It holds `mcexport`, `ring.mclib` and `ring.mm`. Take it from the same release as the app on your calculator. Unpack both archives in one folder and run the commands from there as `./mcsend-*/mcsend` and `./mcexport-*/mcexport`.

To check both archives against the sums, change `macos-arm64` as in Installing by hand:

```sh
grep -e ' mcsend-.*-macos-arm64.tar.gz$' -e ' mcexport-.*-macos-arm64.tar.gz$' SHA256SUMS | shasum -a 256 -c
```

On macOS, remove the quarantine mark from both folders as there.

The commands below use the installed names. By hand, write the path in front.

## Before you start

Quit TI Connect CE. While it is open it holds the USB device, and `mcsend` says the calculator is busy. Plug the calculator's own USB port into your computer and turn it on.

If `mcsend` says "the calculator stopped answering for 120 s", check the cable. Press `2nd` `MODE`, which is QUIT, to reach the home screen, then run the command again. `--timeout SECONDS` changes the 120.

## Listing proofs

```sh
mcsend --proofs
```

It prints one line for each saved proof and changes nothing on the calculator.

```
MP0008  412 bytes  RAM
MP06AF  96 bytes  archive
```

The first column is the variable's name. The digits are the theorem's number in the library. The second is its size. The third says where the calculator keeps it: RAM, or archive for a proof you archived, which My proofs marks with a star. With no proofs it prints "no saved proofs".

## Fetching one

```sh
mcsend --fetch MP0008
```

It writes `MP0008.8xv` in the current directory and prints a line such as "fetched MP0008, 412 bytes, to ./MP0008.8xv". The name may be in either case. An archived proof is fetched the same way as one in RAM, even though the app will not open it.

`--dir DIR` puts the file in DIR instead, which must exist. If the file is already there, `mcsend` refuses and says to pass `--overwrite`, which replaces it.

```sh
mcsend --fetch MP0008 --dir proofs --overwrite
```

## Fetching all

```sh
mcsend --fetch-all --dir proofs
```

It writes one file for each saved proof, in the order `--proofs` lists them. It takes `--dir` and `--overwrite` as `--fetch` does. Without `--overwrite` it checks every file name first and fetches nothing if one exists.

## Turning a proof into a statement

```sh
mcexport MP0008.8xv
```

By hand, run `./mcexport-*/mcexport MP0008.8xv`. It uses the `ring.mclib` and `ring.mm` beside the program. To use others, pass `--library` and `--database`. It replays your steps against the library and checks the result in the database. Then it prints the theorem as a Metamath `$p` statement with your proof. `-o FILE` writes it to FILE in place of the screen. On any failure it writes nothing and says why.

The statement uses the labels of `ring.mm`, so it belongs in that file, not in set.mm.

If it says the proof was made with another library, the `ring.mclib` it used is not the one on the calculator. Use the one from the release you installed. If it says goals are open, finish the proof in the app first and fetch it again.
