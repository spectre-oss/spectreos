// SPDX-License-Identifier: GPL-2.0-only
/* Lab only. Read already requested inputs with their DT polarity. */
static ssize_t lab_contacts_show(struct device *dev,
                                 struct device_attribute *attr, char *buf)
{
	struct gpio_keys_drvdata *d = dev_get_drvdata(dev);
	unsigned int i, seen = 0, active = 0;

	if (!d || d->pdata->nbuttons != 3 || strcmp(d->input->name, "Alert slider"))
		return -ENODEV;

	for (i = 0; i < 3; i++) {
		struct gpio_button_data *b = &d->data[i];
		const struct gpio_keys_button *key = b->button;
		int value;

		if (!b->gpiod || key->type != EV_ABS || key->code != ABS_SND_PROFILE ||
		    (unsigned int)key->value > 2 || (seen & BIT(key->value)))
			return -EINVAL;
		seen |= BIT(key->value);
		value = gpiod_get_value_cansleep(b->gpiod);
		if (value < 0)
			return value;
		if (value)
			active |= BIT(key->value);
	}
	return sysfs_emit(buf, "%u\n", active);
}
static DEVICE_ATTR_RO(lab_contacts);

