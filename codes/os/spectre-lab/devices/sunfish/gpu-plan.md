# Pixel 4a · Libre Adreno 618 plan

See the [complete ASCII test plan and path reference](gpu-plan.txt).

Tasktree Sunfish #58 · 13 December 2026

**Goal** — Produce a repeatable, hardware-rendered Lab frame using only original or verified open-source code. Demonstrate every required GPU executable can be built from source and accepted by this device. Record the platform boot chain separately under #63. Preserve the CPU interface for diagnostics.

## Starting evidence

The [Lab inventory](bound-drivers.txt) shows Adreno binding. MSM DRM, DSI, DPU and the SMMU are built in. Lab has demonstrated CPU rendering and KMS presentation. GPU job completion is unverified. Keep the [DSI clock warnings](runs/crash-capture.md) in #247 separate from GPU submission errors.

The [#95 source review](../../../spectre-nix/docs/sunfish-driver-validation.md#task-95--adreno-618-startup) and [board DTS](../../../../kernel/arch/arm64/boot/dts/qcom/sm7150-google-sunfish.dts) identify three dependencies. Eleven name-only loader tests passed again on 13 December. Reproduce from the workspace root with

```sh
python3 codes/os/spectre-nix/devices/pixel-4a/firmware/gmu/test-adreno-loader.py codes/kernel
```

| Dependency | Evidence | Decision |
|---|---|---|
| ZAP secure startup | Board selects a615_zap.mbn. Both DT variants retain authenticated loading. | #249 first. Find a documented path the actual device accepts for source-built code. If unresolved, mark full acceleration blocked. Keep authentication intact. |
| SQE command processor | Empty loader fixtures fail first on a630_sqe.fw. Existing MIT probes are incomplete. | #251–252 reproduce the toolchain and implement the required command subset from public documentation. |
| GMU power management | The normal path requests a630_gmu.bin. The experimental wrapper skips that request only. | #253–254 compare open HFI work and wrapper feasibility. Require correct power sequencing, idle, thermal constraints and failure cleanup. |

## Work order

1. **Feasibility** · #249. Record the published interface, applicable source terms, signing authority and device acceptance requirements. If no supported path is known, document exactly what is missing. Do not promise full acceleration. Offline tools, tests and Mesa work can still proceed.
2. **Baseline** · #250 after #52. Keep the current image unchanged. Collect the first render-node query or submission error with matching logs and image hashes. Distinguish a missing node, missing firmware, rejected authentication, power failure and GPU fault.
3. **Open components** · #251–255. Reuse Linux MSM and Mesa Freedreno. Build and test original SQE and power work independently. Pin the ARM64 Mesa and libdrm builds. Use a generated offscreen test with deterministic color regions. Test that the harness rejects llvmpipe, softpipe and other CPU fallback paths.
4. **Review and submit** · #256–257. Reject opaque modules, embedded programs, vendor firmware and unexplained build inputs. Require resolved secure startup, matching DT and an auditable manifest. Verify the first bounded job writes the expected result and signals its fence within the timeout. Stop on GPU hang, SMMU fault, reset or unstable display.
5. **Prove rendering** · #162. Record the render node, driver and renderer, successful GPU submission and pixel readback. Change the input pattern and verify the corresponding output. Renderer strings alone are insufficient.
6. **Integrate and repeat** · #258, #163, #259. Present through KMS, test touch and display wake, then verify idle, load and system resume separately. Repeat across cold boots. Archive sanitized results, image and source hashes, licenses, and recovery evidence under #65. Keep blocked dependencies visible.

## Trial boundaries

Use the [Lab source rule](runs/lab-evidence.md). No binary reverse engineering, authentication bypass, flashing, slot changes or persistent phone writes. Keep the known-good RAM image, its manifest and symbols. Use the [host recorder](../../README.md#capture-kernel-errors-on-the-host-task-246) for a self-running test. It owns the serial command channel. Arrange the test before capture or use separate runs. Treat missing final USB messages as inconclusive. Verify same-device Fastboot recovery after each trial.
