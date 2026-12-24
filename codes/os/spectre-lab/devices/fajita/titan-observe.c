// SPDX-License-Identifier: GPL-2.0-only
/* Fajita RAM diagnostic. The platform bus holds the CCI device lock during
 * these callbacks. Do not bind CAMSS, change clock rates or touch sensors.
 */
#include <linux/clk.h>
#include <linux/init.h>
#include <linux/moduleparam.h>
#include <linux/of.h>
#include <linux/platform_device.h>
#include <linux/of_platform.h>

static bool ordered;
module_param(ordered, bool, 0444);
static struct clk *camera_axi;

static int titan_event(struct notifier_block *nb, unsigned long event, void *data)
{
	struct device *dev = data;
	struct device_node *node;
	struct clk *clk;

	if (!of_device_is_compatible(dev->of_node, "qcom,sdm845-cci"))
		return NOTIFY_DONE;
	switch (event) {
	case BUS_NOTIFY_BIND_DRIVER:
		node = of_find_compatible_node(NULL, NULL, "qcom,sdm845-camss");
		if (!node)
			return NOTIFY_DONE;
		clk = of_clk_get_by_name(node, "gcc_camera_axi");
		of_node_put(node);
		if (IS_ERR(clk)) {
			pr_info("titan-lab lookup=%ld\n", PTR_ERR(clk));
			return NOTIFY_DONE;
		}
		camera_axi = clk;
		pr_info("titan-lab begin ordered=%d\n", ordered);
		break;
	case BUS_NOTIFY_DRIVER_NOT_BOUND:
	case BUS_NOTIFY_BOUND_DRIVER:
		if (!camera_axi)
			return NOTIFY_DONE;
		clk_put(camera_axi);
		camera_axi = NULL;
		pr_info("titan-lab released bound=%d\n", event == BUS_NOTIFY_BOUND_DRIVER);
		break;
	}
	return NOTIFY_DONE;
}

static struct notifier_block titan_observer = { .notifier_call = titan_event };

static struct platform_device *__init find_platform(const char *compatible)
{
	struct device_node *node;
	struct platform_device *pdev;

	node = of_find_compatible_node(NULL, NULL, compatible);
	if (!node)
		return NULL;
	pdev = of_find_device_by_node(node);
	of_node_put(node);
	return pdev;
}

static int __init titan_observe(void)
{
	struct platform_device *cci, *gcc;
	struct device_link *link = NULL;

	if (!of_machine_is_compatible("oneplus,fajita"))
		return 0;

	/* SDM845 camera AHB and XO are critical clocks supplied by GCC.
	 * Require its successful probe before the CCI power-domain attach.
	 * Do not change any clock rates or request a runtime PM vote.
	 */
	cci = find_platform("qcom,sdm845-cci");
	gcc = find_platform("qcom,gcc-sdm845");
	if (ordered && cci && gcc)
		link = device_link_add(&cci->dev, &gcc->dev,
				       DL_FLAG_AUTOPROBE_CONSUMER);
	pr_info("titan-lab ordered=%d cci=%d gcc=%d link=%d\n",
		ordered, !!cci, !!gcc, !!link);
	if (cci)
		put_device(&cci->dev);
	if (gcc)
		put_device(&gcc->dev);
	return bus_register_notifier(&platform_bus_type, &titan_observer);
}
subsys_initcall(titan_observe);
