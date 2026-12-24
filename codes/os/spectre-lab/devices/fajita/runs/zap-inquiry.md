# GPU firmware authorization on retail OnePlus 6T

> Archived firmware work. Follow the [current kernel driver scope](../HANDOFF.md).
> Replacement firmware and signing tasks are on hold. Keep the inquiry unsent.

Draft for [OnePlus support](https://service.oneplus.com/at) and
[Qualcomm developer support](https://www.qualcomm.com/support).

Hello,

We are developing an independently written, freely licensed Adreno 630
firmware stack for Linux on the OnePlus 6T (Fajita, SDM845). The public
OnePlus SDM845 kernel associates the GPU ZAP image with Peripheral
Authentication Service ID 13.

Could you route these questions to the team responsible for GPU firmware
signing on production OnePlus 6T devices?

1. Does this model support owner key enrollment or delegated signing for
   independently built GPU ZAP images? Which organization controls approval?
2. Is there a published specification for building a compatible image and
   validating it without permanent changes to the handset?
3. If approval requires a signing service, can independent developers submit
   rebuilt versions and redistribute the corresponding libre source and
   signed artifacts? What terms and device variants apply?
4. If there is no supported route for this model, could you confirm that
   limitation in writing?

We want to preserve the existing security policy and Android installation.
We are seeking documentation and an authorized process only.

Thank you.
