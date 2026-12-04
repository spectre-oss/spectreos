/*
 * Map the nested 4096-byte-sector GPT Linux root partition inside Pixel 4a's
 * Android `userdata` block device onto a bounded loop device.
 *
 * Reads the nested GPT directly from userdata (LBA 1 at offset 4096) so the
 * loop offset and size always match the on-disk nested partition geometry
 * without hardcoding device-specific byte offsets.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <glob.h>
#include <linux/loop.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <unistd.h>

#define SECTOR_SIZE 4096ULL

static uint32_t read_le32(const uint8_t *p)
{
	return (uint32_t)p[0] | ((uint32_t)p[1] << 8) |
	       ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

static uint64_t read_le64(const uint8_t *p)
{
	return (uint64_t)read_le32(p) | ((uint64_t)read_le32(p + 4) << 32);
}

static int open_userdata(void)
{
	glob_t files = { 0 };
	int userdata = -1;

	if (glob("/sys/class/block/*/uevent", 0, NULL, &files) == 0) {
		for (size_t i = 0; i < files.gl_pathc; i++) {
			FILE *event = fopen(files.gl_pathv[i], "r");
			char line[256], path[256] = "";
			int matches = 0;

			if (!event)
				continue;
			while (fgets(line, sizeof(line), event)) {
				if (strcmp(line, "PARTNAME=userdata\n") == 0)
					matches = 1;
				if (strncmp(line, "DEVNAME=", 8) == 0)
					snprintf(path, sizeof(path), "/dev/%.240s", line + 8);
			}
			fclose(event);
			if (matches && path[0]) {
				path[strcspn(path, "\n")] = '\0';
				userdata = open(path, O_RDWR | O_CLOEXEC);
				break;
			}
		}
	}
	globfree(&files);
	return userdata;
}

static int find_nested_root_bounds(int fd, uint64_t *out_offset, uint64_t *out_size)
{
	uint8_t hdr[512];
	if (pread(fd, hdr, sizeof(hdr), SECTOR_SIZE) != sizeof(hdr))
		return -1;
	if (memcmp(hdr, "EFI PART", 8) != 0)
		return -1;

	uint64_t entries_lba = read_le64(hdr + 72);
	uint32_t num_entries = read_le32(hdr + 80);
	uint32_t entry_size = read_le32(hdr + 84);
	if (entry_size < 128 || entry_size > 1024 || num_entries == 0 || num_entries > 128)
		return -1;

	uint64_t best_off = 0, best_sz = 0;
	uint8_t ent[1024];
	for (uint32_t i = 0; i < num_entries; i++) {
		uint64_t pos = entries_lba * SECTOR_SIZE + (uint64_t)i * entry_size;
		if (pread(fd, ent, entry_size, pos) != (ssize_t)entry_size)
			return -1;
		int empty = 1;
		for (int j = 0; j < 16; j++) {
			if (ent[j] != 0) {
				empty = 0;
				break;
			}
		}
		if (empty)
			continue;

		uint64_t first_lba = read_le64(ent + 32);
		uint64_t last_lba = read_le64(ent + 40);
		if (last_lba < first_lba)
			continue;

		uint64_t off = first_lba * SECTOR_SIZE;
		uint64_t sz = (last_lba - first_lba + 1ULL) * SECTOR_SIZE;

		/* Check ext4 superblock magic (0xEF53) and volume label NIXOS_SYSTEM */
		uint8_t sb[1024];
		if (pread(fd, sb, sizeof(sb), off + 1024) == sizeof(sb)) {
			if (sb[56] == 0x53 && sb[57] == 0xef &&
			    strncmp((const char *)(sb + 120), "NIXOS_SYSTEM", 12) == 0) {
				*out_offset = off;
				*out_size = sz;
				return 0;
			}
		}
		/* Fallback: track largest non-ESP partition */
		if (sz > best_sz) {
			best_off = off;
			best_sz = sz;
		}
	}

	if (best_sz > 0) {
		*out_offset = best_off;
		*out_size = best_sz;
		return 0;
	}
	return -1;
}

int main(int argc, char **argv)
{
	uint64_t offset = 0, size = 0;
	int explicit_bounds = (argc == 3);
	if (explicit_bounds) {
		offset = strtoull(argv[1], NULL, 10);
		size = strtoull(argv[2], NULL, 10);
	}

	int userdata = -1;
	for (int attempt = 0; attempt < 30 && userdata < 0; attempt++) {
		userdata = open_userdata();
		if (userdata < 0)
			sleep(1);
	}
	if (userdata < 0) {
		fputs("sunfish-root-loop: timed out waiting for userdata\n", stderr);
		return 1;
	}

	if (!explicit_bounds) {
		if (find_nested_root_bounds(userdata, &offset, &size) != 0) {
			fputs("sunfish-root-loop: could not locate nested NIXOS_SYSTEM partition in userdata GPT\n", stderr);
			return 1;
		}
	}

	int control = open("/dev/loop-control", O_RDWR | O_CLOEXEC);
	if (control < 0) {
		perror("open /dev/loop-control");
		return 1;
	}
	int index = ioctl(control, LOOP_CTL_GET_FREE);
	if (index < 0) {
		perror("LOOP_CTL_GET_FREE");
		return 1;
	}
	char path[64];
	snprintf(path, sizeof(path), "/dev/loop%d", index);
	int loop = open(path, O_RDWR | O_CLOEXEC);
	if (loop < 0) {
		perror("open loop");
		return 1;
	}

	struct loop_config config = {
		.fd = userdata,
		.block_size = SECTOR_SIZE,
		.info = {
			.lo_offset = offset,
			.lo_sizelimit = size,
		},
	};
	if (ioctl(loop, LOOP_CONFIGURE, &config) != 0) {
		perror("LOOP_CONFIGURE");
		return 1;
	}

	printf("%s %llu %llu\n", path, (unsigned long long)offset, (unsigned long long)size);
	return 0;
}
