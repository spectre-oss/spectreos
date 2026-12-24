# Sunfish hardware checklist

Tasktree project `sunfish` · 2026-12-12 · #141

Run `~/tasktree sunfish resume` for current status or `~/tasktree sunfish ID` for an item. This is a snapshot. The first two sections track Lab tooling and source review. The remaining sections track features. #54 already existed. Parent tasks retain their original acceptance criteria.

Use only original or verified open-source code in SpectreLab. See the [source rule and test evidence](runs/lab-evidence.md). A Lab pass applies only to the named behavior. An open task may need a driver, a test, a source review or confirmation that this board has the feature. Resolve absent hardware with evidence. Never count an unavailable component as working.

For each driver record source path, revision, license, Kconfig, built-in or module, binding, firmware status, test result and recovery. Use #131 to reconcile [bound paths](bound-drivers.txt) with the full module inventory. Record physical tests under #132 and source or firmware blockers under #53 and #65. No flash or storage writes.

## Unattended Lab run

See [#245 measurements](runs/run245.md) for the read-only run on the Torch image.
“Measured” records a successful built-in test while #52 and the parent
acceptance gate remain open. “Unavailable” applies to this image only.

## Existing Lab work

Completed work includes #116 USB login, #134 display blanking, #135 grid, #136 layout switching, #137 restart dispatch and #140 touch trace and [#124 Android return](runs/run124.md). The current Power gestures supersede #139. Open items include #122 timed recovery, #123 display restoration, #138 Volume Up, #126–129 iteration speed and replacement, #130 optional transport, #131–133 inventory, testing and device archive.

## Lab

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #142 | #125 | Power gestures and menu | Lab pass | Confirm tap sleep and wake, medium select and long menu with the owner on 4dd677fe. |
| #143 | #125 | USB telemetry isolation | Lab pass | Verify live touch and buttons while the ACM telemetry worker waits without a host reader on 4dd677fe. |
| #144 | #130 | Interactive dual ACM shell | Lab pass | Verify PTY, command status, stderr, 64 KiB transfer and client reconnect without NCM on f769bb89. |
| #145 | #130 | Physical USB reconnect | Open | Verify unplug and reconnect with the same phone, responsive UI, fresh authenticated session and no stale reader. |
| #146 | #130 | Optional SSH-free profile | Open | Build and check a report-only image without Dropbear or NCM, retaining the timer, UI and storage isolation. Keep authenticated remote commands separate. |
| #147 | #125 | Power menu shutdown | Open | Verify the explicit power-off choice and recovery with an observer. Do not equate transport loss with shutdown. |

## Source

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #148 | #65 | Kernel input provenance | Open | Match every linked object, DT input, generated source and module to original or open source with compatible terms. Reject unresolved binary inputs before use. |
| #149 | #65 | Embedded code inventory | Open | Check build inputs and source declarations for embedded code, external firmware selectors and initramfs contents. Record exclusions and hashes without inspecting blobs. |
| #150 | #65 | Automated Lab source check | Open | Test a build check against approved sources and a synthetic unapproved input. Verify the latter is rejected before packaging. |

## Display and input

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #151 | #64 | Rear LED torch | Lab pass | Confirm continuous low brightness, visible light, timed stop and zero readback on a4bba96f with leds-qcom-flash. Exclude strobe. |
| #152 | #64 | Power button | Lab pass | Confirm pm8941-pwrkey input, DSI blank and wake, selection and long menu in Lab on 4dd677fe. |
| #153 | #64 | Volume Down | Lab pass | Confirm gpio-keys moves focus once per press and wraps the launcher on device. See #138. |
| #154 | #64 | Volume Up | Open | Compare key 115 press and release with a known-working unit. No events observed here, including reported Fastboot failure. Resolve #138. |
| #155 | #55 | Single-touch coordinates | Lab pass | Confirm STMFTS contact, motion and lift with visible finger tracking on the physical panel. See #140. |
| #156 | #55 | Touch cold start | Open | Record first contact latency and any -110 retry across cold boots. Check the automatic targeted reprobe. |
| #157 | #55 | Multitouch | Open | Validate independent contacts, crossing paths and release for multiple slots. |
| #158 | #55 | Touch resume | Open | Compare mapping and contact release across two real system suspend cycles. |
| #159 | #55 | Touch wake | Open | Verify optional wake policy, unintended wake and idle current. Restore prior policy. |
| #160 | #13 | OLED panel and DSI | Open | Verify AMS581VF01 scanout, test patterns and panel error counters before and after suspend. Lab UI already visible. |
| #161 | #13 | Backlight | Open | Compare requested and observed brightness across safe levels and restore the original value after resume. |

## Graphics

See the [libre Adreno 618 plan](gpu-plan.txt) for Tasktree #249–259 and the [supervised RAM baseline](runs/run260.md) for #260.

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #162 | #58 | Adreno 618 GPU | Open | Verify a hardware-rendered frame and renderer identity without software fallback. Bound Adreno alone is insufficient. Track a630 requests. |
| #163 | #58 | GPU power management | Open | Compare idle and active clocks and repeat an accelerated frame after resume. |

## Camera

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #164 | #56 | Camera power rails | Open | Verify SLG51000 sequencing and cleanup after opening and closing a sensor. |
| #165 | #56 | CAMSS capture | Open | Verify CSI receiver, media graph and frame delivery without proprietary camera code. |
| #166 | #56 | Rear IMX363 | Open | Capture and validate rear frames at supported link frequencies. Check clean stream stop. |
| #167 | #56 | Front IMX355 | Open | Capture and validate front frames and repeat stream start after close. |
| #168 | #56 | Rear focus | Open | Verify LC898219 movement changes measured sharpness and returns to idle. |
| #169 | #56 | Rear stabilization | Open | Review LC898123F40 source and controller dependencies before enabling. Verify stabilization independently of focus. |
| #170 | #56 | Camera calibration | Open | Determine public calibration interface and license. Validate correction without exporting private EEPROM contents. |
| #171 | #56 | Synchronized camera flash | Open | Verify documented capture synchronization and return to off separately from the torch test. |

## Audio and media

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #172 | #60 | Audio routing | Open | Validate the ASoC card, route selection and cleanup with an open audio path. |
| #173 | #60 | Main speaker | Open | Verify low-level playback, channel assignment and mute with the CS35L41 path. |
| #174 | #60 | Earpiece | Open | Verify receiver playback and isolation from the main speaker at low level. |
| #175 | #60 | Primary microphone | Open | Verify short consented input-level response and stop, without storing recordings. |
| #176 | #60 | Secondary microphone | Open | Identify the secondary capture path and verify independent response. |
| #177 | #60 | RT5514 DSP | Open | Reconcile I2C and SPI functions and prove the available open capture path with DSP dependencies documented. |
| #178 | #60 | Headphone jack | Open | Verify 3.5 mm insertion, stereo output and removal routing. |
| #179 | #60 | Wired headset microphone | Open | Verify analog headset mic selection, capture level and return to internal input. |
| #180 | #60 | Headset buttons | Open | Verify headset button press and release without false audio route changes. |
| #181 | #60 | Venus video decoding | Open | Validate hardware decoding of a generated clip with frame checks and software fallback excluded. |
| #182 | #60 | Venus video encoding | Open | Validate hardware encoding of generated frames with a decode round trip. |

## Wireless

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #183 | #59 | Wi-Fi station | Open | Verify association, data transfer and reconnect on a test network using an open driver. |
| #184 | #59 | Wi-Fi access point | Open | Verify AP mode with an authorized local client and clean teardown. |
| #185 | #59 | Wireless regulatory data | Open | Verify lawful channel selection and source and license of regulatory and board data. |
| #186 | #59 | Bluetooth Classic | Open | Verify WCN3990 startup, pairing, data and reconnect with an owned peripheral. |
| #187 | #59 | Bluetooth LE | Open | Verify discovery and a GATT read on an owned test peripheral. |
| #188 | #59 | Bluetooth audio | Open | Check audio playback and clean disconnect with an owned headset. |
| #189 | #57 | NFC controller | Open | Verify ST21NFC identity, interrupts and repeat NCI open and close. |
| #190 | #57 | NFC reader | Open | Read a known test tag and verify repeat discovery without collecting identifiers. |
| #191 | #57 | Embedded secure element | Open | Identify the ST54J interface and demonstrate documented non-sensitive service availability separately from tag reading. |

## Cellular and location

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #192 | #61 | Modem control | Open | Verify modem service readiness through public interfaces and document signed dependencies. |
| #193 | #61 | Physical SIM | Open | Verify test SIM detection and removal without recording identifiers. |
| #194 | #61 | eSIM | Open | Verify documented eUICC service availability without changing profiles. |
| #195 | #61 | Cellular data | Open | Verify authorized LTE data with transfer counters, IPA dependence and teardown. |
| #196 | #61 | Voice calling | Open | Verify an approved test call and two-way routing without recording content. |
| #197 | #61 | SMS | Open | Verify consented test delivery without storing numbers or message contents. |
| #198 | #61 | GNSS | Open | Verify a location fix and time to fix without retaining coordinates. |

## Security

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #199 | #62 | Fingerprint input | Open | Confirm the actual sensor interface and touch interrupt separately from the bound lab stub. |
| #200 | #62 | Fingerprint matching | Open | Verify consented matching through an open path without exporting biometric data or altering Android enrollment. |
| #201 | #62 | Hardware-backed keys | Open | Inventory Titan M and trusted services through public interfaces. Verify disposable key operation only if an open path exists. |
| #202 | #62 | Hardware random source | Measured | Verify qcom_rng binding and successful bounded reads without saving bytes. |

## Sensors

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #203 | #64 | Accelerometer | Unavailable | Check LSM6DSR axis orientation and static gravity response. Identify the sensor hub path first. |
| #204 | #64 | Gyroscope | Unavailable | Verify signed rotation on each axis and still bias via the documented sensor path. |
| #205 | #64 | Magnetometer | Unavailable | Confirm board identity and heading changes under rotation. |
| #206 | #64 | Barometer | Unavailable | Confirm presence and plausible pressure samples against a reference. |
| #207 | #64 | Proximity | Unavailable | Verify covered and clear transitions and interrupt recovery. |
| #208 | #64 | Ambient light | Unavailable | Verify changing lux in dark and bright conditions independently of panel brightness. |
| #209 | #64 | Sensor hub | Unavailable | Map sensor routing, timestamps and batching. Record unavailable firmware without importing it. |
| #210 | #64 | Body proximity sensing | Unavailable | Confirm board support and documented SAR sensor availability without modifying radio controls. |

## Power and USB

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #211 | #64 | Battery fuel gauge | Unavailable | Compare PM6150 QG voltage, capacity, current and status with reference evidence under no-charge conditions. |
| #212 | #64 | Charger reporting | Unavailable | Validate SMB status and fault decoding with passive reads. Keep charging isolated and do not write charger settings. |
| #213 | #64 | Thermal sensors | Measured | Correlate TSENS zones with plausible idle readings and changing workload. |
| #214 | #64 | Thermal cooling | Partial | Verify cooling device bindings and normal policy operation without changing safety limits. |
| #215 | #64 | System suspend | Open | Verify actual system sleep, wake source, idle draw and repeated recovery. Display blanking alone is insufficient. |
| #216 | #64 | RTC | Partial | Check RTC time progression and alarm wake using a temporary alarm with cleanup. |
| #217 | #64 | USB serial gadget | Lab pass | Verify authenticated dual ACM communication and independent UI without an ACM reader. Physical reconnect tracked separately. |
| #218 | #64 | USB NCM | Lab pass | Verify USB network enumeration and authenticated command exchange in the separate NCM Lab profile. See #116 and #137. |
| #219 | #64 | USB Type-C orientation | Open | Verify both plug orientations and role reporting without changing power policy. |
| #220 | #64 | USB host OTG | Open | Verify a non-storage peripheral with a compatible supervised setup and return to device mode. |
| #221 | #64 | USB high-speed PHY | Partial | Record negotiated USB speeds and transfers on supported cable and host combinations. |
| #222 | #64 | USB audio accessory | Open | Check FSA4480 routing where supported and restore normal USB operation. |

## Core platform

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #223 | #64 | CPU cores | Measured | Verify CPU topology, scheduler activity and idle return for all cores. |
| #224 | #64 | CPU frequency | Measured | Verify qcom-cpufreq-hw policy domains and frequency transitions under ordinary load. |
| #225 | #64 | RAM | Measured | Check available memory against reserved regions and a bounded userspace pattern test. |
| #226 | #64 | Internal UFS storage | Open | Reconcile UFS host and PHY source and disabled DT with existing read-only evidence. Keep Lab storage disabled. Live storage acceptance requires separate authorization. |
| #227 | #64 | PMIC regulators | Open | Map supply consumers and verify requested versus observed rail states passively. |
| #228 | #64 | GPIO and pin control | Open | Verify SM7150 TLMM and SPMI pin assignments against functioning consumers without forcing pins. |
| #229 | #64 | I2C | Open | Verify GENI I2C transactions via a known bound consumer without raw bus probing. |
| #230 | #64 | SPI | Open | Verify a documented SPI consumer and clean transfer completion. |
| #231 | #64 | SPMI | Open | Verify PMIC identification and a read-only consumer transaction. |
| #232 | #64 | Clock controllers | Open | Correlate GCC, display, camera and video clock consumers with functional transitions. |
| #233 | #64 | Interconnect | Open | Check SM7150 bandwidth votes and return to idle during a verified display workload. |
| #234 | #64 | IOMMU | Open | Confirm SMMU domain assignment and absence of DMA faults during repeated scanout. |
| #235 | #64 | Interrupt routing | Open | Correlate GPIO and wake interrupt counts with known key events. |
| #236 | #64 | Watchdog | Open | Reconcile qcom_wdt handoff and bounded recovery without forcing a reset. |

## Boot and controllers

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #237 | #63 | Boot handoff | Open | Document ROM, signed boot stages and source-built DT path separately from Lab EFI boot. Reconcile #101. |
| #238 | #63 | DDR initialization | Open | Document the source and ownership of memory training and inherited configuration from public evidence. |
| #239 | #63 | Power controller | Open | Map RPMh and AOSS services to open drivers and external controller dependencies. |
| #240 | #63 | Serial engine firmware | Open | Reconcile GENI engine startup with prior-stage loading and documented source availability. |
| #241 | #53 | Audio DSP | Open | Reconcile ADSP startup, service readiness and firmware provenance with the no-blob profile. |
| #242 | #53 | Compute DSP | Open | Reconcile CDSP startup and client availability with public source and firmware requirements. |
| #243 | #53 | Modem remote processor | Open | Record modem remoteproc state and missing signed dependencies without enabling storage-backed services. |
| #244 | #53 | IPA controller | Open | Determine IPA firmware requirements and source availability independently of the modem control path. |

## Haptics

| ID | Parent | Feature | Result | Check |
|---|---|---|---|---|
| #54 | #20 | DRV2624 vibration | Partial | Verify timed playback, cancellation and repeat without proprietary waveform data. Reuse #23 and #46. |
