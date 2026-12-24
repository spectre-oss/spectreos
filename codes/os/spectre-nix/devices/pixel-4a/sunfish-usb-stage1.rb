# The USB role switch can register DWC3 after configfs is mounted.
# Yield to the task scheduler so udev and root discovery can still run.
class Tasks::SetupGadgetMode < SingletonTask
  def _try_run_task
    return super if @ran || !dependencies_fulfilled?
    return super unless mode == "gadgetfs" && !Configuration["boot"]["usb"]["features"].empty?
    return super unless Dir.glob("/sys/class/udc/*").empty?

    # Stay below the scheduler's three-second hung-task notification.
    now = Process.clock_gettime(Process::CLOCK_MONOTONIC)
    @sunfish_wait_start ||= now
    return false if now - @sunfish_wait_start < 2

    $logger.warn("Sunfish USB controller unavailable after 2 seconds, continuing without a gadget")
    @ran = true
  end
end
