# Privacy

PencilCAD keeps your designs on your computer. This page lists everything the app sends over
the network by itself, and how to turn it off.

| What | When | Off switch |
|---|---|---|
| [Update check](book/src/guide/updates.md) | At start and once a day | Preferences › General › Updates, `SOLIDCRAFT_UPDATE_CHECK=0`, policy `CheckForUpdates` |

The update check asks GitHub for PencilCAD's latest release. Builds you compile yourself never
check. Everything else that reaches the network does so only when you ask, such as the Assistant
with an online model or opening a design link.

## No usage statistics

PencilCAD collects no usage statistics. The code it is based on can (the `usage-stats` cargo
feature), but PencilCAD builds without it: no counting, no notice and no network code for it, and
Preferences › Privacy says **Usage statistics: not included in this build**. PencilCAD has no
server to send them to.

## No ticket server

**Report a bug** opens a public GitHub issue draft in your browser. PencilCAD uploads nothing:
you see the whole text, and you decide whether to post it.
