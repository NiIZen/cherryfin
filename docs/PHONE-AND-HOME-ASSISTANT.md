# Phone and Home Assistant

The phone works on its own, without Home Assistant and without an app from a store. Home Assistant only adds three extras: a notification when the TV wants something typed, one when a title you asked for has arrived, and a camera picture on the TV.

Phone, TV and Home Assistant have to be in the same home network.

## Phone

**Typing:** The sign-in and search screens show a QR code. Scan it with the camera of the phone, type or paste there, and the text appears on the TV. Nothing has to be set up.

**Remote control and browsing:**

1. On the TV, open **Settings → Server and app → Phone and other devices → Connect phone**.
2. Scan the code and open the link.
3. Add the page to the home screen of the phone, so it opens like an app.

There you can browse the library, start titles on the TV, skip, and choose audio and subtitles. Anyone with the code can take control; **Disconnect phone** makes it invalid.

The link contains the address of the TV. Give the TV a fixed address in your router, otherwise the link stops working when the address changes.

## Notification when something is to be typed

When the search, the sign-in or the form for a service opens on the TV, the app calls a webhook in Home Assistant. An automation turns it into a notification; tapping it opens the typing page. You need the Home Assistant app on the phone.

1. In Home Assistant, create an automation, choose **Edit in YAML** and paste this:

```yaml
alias: "Cherryfin: type on the phone"
description: Notifies the phone while the TV waits for text and takes the note back afterwards.
mode: queued
max: 5
triggers:
  - trigger: webhook
    webhook_id: CHANGE-ME-to-a-long-random-text
    allowed_methods: [POST]
    local_only: true
conditions: []
actions:
  - if:                                            # something you asked for has arrived
      - condition: template
        value_template: "{{ trigger.json.ready | default(false) == true }}"
    then:
      - if:
          - condition: template
            value_template: "{{ trigger.json.kind | default('') in ['MEDIA_AVAILABLE', 'TEST_NOTIFICATION'] }}"
        then:
          - action: notify.mobile_app_your_phone
            data:
              title: "{{ trigger.json.title }}"
              message: "{{ trigger.json.text }}"
      - stop: Done
  - if:                                            # the TV waits for text
      - condition: template
        value_template: >-
          {{ trigger.json.open == true
             and (trigger.json.url | default('')).startswith('http://192.168.1.60:') }}
    then:
      - action: notify.mobile_app_your_phone
        data:
          title: "{{ trigger.json.title }}"
          message: "{{ trigger.json.text }}"
          data:
            tag: cherryfin
            url: "{{ trigger.json.url }}"          # iPhone
            clickAction: "{{ trigger.json.url }}"  # Android
    else:
      - action: notify.mobile_app_your_phone
        data:
          message: clear_notification
          data:
            tag: cherryfin
```

2. Change three things: the **webhook ID** (a long random text of letters, digits, `-` and `_`; it works like a password), the **address of your TV** instead of `192.168.1.60`, and the **name of your phone** instead of `notify.mobile_app_your_phone` (in all three places).
3. On the TV, open **Settings → Server and app → Phone and other devices → Home Assistant**. Enter the address of Home Assistant, for example `192.168.1.20:8123`, and then the webhook ID only, not the whole webhook address. Pasting it on the phone through the QR code is easiest.

The app checks that Home Assistant answers at this address. It cannot check the webhook ID: if no notification arrives, compare the ID first.

## Notification when a requested title has arrived

With [Seerr](https://github.com/seerr-team/seerr) connected (**Settings → Discover**), the app looks every few minutes whether something you asked for can be watched now. It says so on the TV and calls the webhook from above, so the phone hears about it too. For a series it tells once when the first episodes are there and once when the season is complete.

The app can only look while it runs. To be told with the TV off as well, open **Settings → Discover → When a request has arrived → Notify even when the TV is off**. The app then enters Home Assistant as a webhook in Seerr, and Seerr sends a test notification. This needs the API key of a Seerr administrator, and Seerr has to reach Home Assistant in your home network. A different webhook that is already entered in Seerr is left alone. To undo it, turn the webhook off in Seerr under **Settings → Notifications → Webhook**.

## Camera picture on the TV

An automation can show a camera in the corner, over movies and pages alike, while the app is open. This needs the [LG webOS TV integration](https://www.home-assistant.io/integrations/webostv/). Example for a doorbell:

```yaml
alias: "Cherryfin: camera when the doorbell rings"
mode: single
triggers:
  - trigger: state
    entity_id: binary_sensor.your_doorbell
    to: "on"
conditions:
  - condition: state
    entity_id: media_player.your_lg_tv
    attribute: app_id
    state: org.cherryfin.nativetv
actions:
  - action: webostv.command
    data:
      entity_id: media_player.your_lg_tv
      command: system.launcher/launch
      payload:
        id: org.cherryfin.nativetv
        params:
          camera:
            snapshot: "http://192.168.1.20:8123/api/camera_proxy/camera.your_camera?token={{ state_attr('camera.your_camera', 'access_token') }}"
            label: Front door
            seconds: 120
            alert: true
```

- `snapshot` has to be an `http://` address with the IP address of Home Assistant in your home network. Host names, HTTPS and addresses on the internet are refused.
- `seconds` is how long the picture stays, 10 to 1800. Back closes it earlier.
- `alert: true` also pauses a running movie. This can be turned off under **Settings → Playback → Camera during movies**.
- The condition keeps the automation from opening the app while something else is on.

## Opening a title from an automation

The same command with `params: { itemId: "…" }` opens a title. The ID is in the address of its page in the Jellyfin web interface, after `id=`.
