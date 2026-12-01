# capinfos

**What it does:** Summarises a capture file: format, packet count, duration, interfaces, hashes.

**Use it when:** you want a quick look at a capture before analysing it, or to confirm it is complete.

**Skip it when:** you need the contents of the traffic (`tshark`).

**Commands:**
- `capinfos FILE`
- `capinfos -T -m FILE` (one tab-separated line, easy to compare)

**Reading the output:** Check the packet count, the time span, the capture comment (can hold a hint) and the link type. A very short duration with many packets suggests a scripted or local test capture.

**Pitfalls:** It tells you nothing about what is inside the packets.

**Next:** Contents: `tshark -r FILE -q -z io,phs`.
