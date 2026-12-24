# Exercise the packaged Mobile NixOS task with simulated sysfs and configfs.
root = File.expand_path("..", __dir__)
mobile = File.join(root, "mobile-nixos")
module Singleton
end
module System
  def self.write(path, value)
    $writes << [path, value]
  end
  def self.symlink(src, dest)
    $links << [src, dest]
  end
end
module FileUtils
  def self.mkdir_p(path)
    $dirs << path
  end
end
class Dir
  def self.children(path)
    raise path unless path == "/sys/class/udc"
    $controllers
  end
  def self.glob(pattern)
    raise pattern unless pattern == "/sys/class/udc/*"
    $controllers.map { |c| "/sys/class/udc/#{c}" }
  end
end
module Process
  def self.clock_gettime(clock)
    raise unless clock == CLOCK_MONOTONIC
    $time
  end
end
class Log
  def debug(message); end
  def info(message); end
  def warn(message); $warnings << message; end
end
$logger = Log.new
def log(message); end
Configuration = {
  "boot" => {"usb" => {"features" => ["ncm"], "functions" => {"ncm" => "ncm.usb0"}}},
  "usb" => {"mode" => "gadgetfs", "idVendor" => "18D1", "idProduct" => "D001"},
  "device" => {"name" => "google-sunfish"},
  "nixos" => {"boot" => {"specialFileSystems" => {}}}
}
load File.join(mobile, "boot/init/lib/task.rb")
class Task
  def add_dependency(*args); end
  def dependencies_fulfilled?; $mounted; end
end
Targets = {SwitchRoot: Task.new}
upstream = File.join(mobile, "modules/stage-1/tasks/usb-gadget-task.rb")
guard = File.join(root, "devices/pixel-4a/sunfish-usb-stage1.rb")
load guard if ARGV.first == "early"
load upstream
load guard if ARGV.empty? || ARGV.first == "late"

def scenario(name, delay)
  $writes, $dirs, $links, $warnings = [], [], [], []
  $controllers = []
  $time = 0
  $mounted = false
  task = Tasks::SetupGadgetMode.new
  raise if task._try_run_task
  $mounted = true
  (0..20).each do |i|
    $time = 10 + i / 10.0
    $controllers = ["dummy_udc.0"] if i == delay
    task._try_run_task
    break if task.ran
    raise "premature configfs changes" unless $dirs.empty? && $writes.empty?
  end
  raise "boot blocked" unless task.ran
  task._try_run_task
  if delay
    expected = [["/sys/kernel/config/usb_gadget/g1/UDC", "dummy_udc.0"]]
    binds = $writes.select { |path, value| path.end_with?("/UDC") }
    raise "#{name} unexpected binding #{binds.inspect}" unless binds == expected
    raise unless $links.length == 1 && $links.first.first.end_with?("/functions/ncm.usb0")
    raise unless $warnings.empty? && $time == 10 + delay / 10.0
  else
    raise unless $writes.empty? && $dirs.empty? && $links.empty?
    raise unless $warnings.length == 1 && $time == 12
  end
  puts "#{name} passed"
end
scenario("ready", 0)
scenario("delayed", 7)
scenario("deadline", 20)
scenario("absent", nil)
