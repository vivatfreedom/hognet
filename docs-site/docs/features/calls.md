# Calls

Voice calls are part of the active HOGNET roadmap and are being integrated into the client.

## Current Direction

Calls use HOGNET signaling for invite, offer, answer, candidates, decline, and hangup state. WebRTC
handles media. A call relay capability can provide TURN credentials when direct media paths are not
available.

## User Experience Work

Current call UX work includes:

- active call screens;
- incoming and outgoing call states;
- call history rows in chat;
- device selection on desktop;
- connection quality indicators;
- ringback and ringtone behavior;
- Android background call surfacing where foreground sync is active.

## Infrastructure

Normal messaging does not require TURN. Call relay support is only for media fallback.
