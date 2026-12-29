import unittest
from unittest.mock import Mock

from codex_bridge import Codex, parse


class BridgeTest(unittest.TestCase):
    def test_text_only_envelope(self):
        message = dict(kind="message", role="user", parts=[dict(kind="text", text="Hello")])
        request = dict(jsonrpc="2.0", method="message/send",
                       params=dict(metadata={"model": "chosen"}, message=message))
        self.assertEqual(parse(request), ("chosen", "Hello", None))
        message["parts"].append(dict(kind="file"))
        with self.assertRaises(ValueError):
            parse(request)
        request["method"] = "thread/start"
        with self.assertRaises(ValueError):
            parse(request)

    def test_resume_preserves_policy_and_correlates_replies(self):
        agent = Codex.__new__(Codex)
        agent.recent = Mock(return_value=[dict(id="mine", active=False)])
        agent.rpc = Mock(side_effect=[dict(thread=dict(id="mine")), dict(turn=dict(id="t"))])
        agent.recv = Mock(side_effect=[
            dict(method="item/completed", params=dict(threadId=thread, turnId="t",
                 item=dict(type="agentMessage", text=thread))) for thread in ("mine", "other")
        ] + [dict(method="turn/completed", params=dict(threadId="mine",
                                                     turn=dict(id="t", status="completed")))])
        self.assertEqual(agent.chat("m", "hello", "mine"), ("mine", "mine"))
        self.assertEqual(agent.rpc.call_args_list[0].args,
                         ("thread/resume", dict(threadId="mine", excludeTurns=True)))
        self.assertEqual(agent.rpc.call_args_list[1].args[1]["model"], "m")

    def test_active_or_unknown_chats_are_never_modified(self):
        agent = Codex.__new__(Codex)
        agent.recent = Mock(return_value=[dict(id="busy", active=True)])
        agent.rpc = Mock()
        for context in ["busy", "unknown"]:
            with self.assertRaises(ValueError):
                agent.chat("m", "prompt", context)
        agent.rpc.assert_not_called()


if __name__ == "__main__":
    unittest.main()
