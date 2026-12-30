import asyncio
import os
import unittest
from datetime import datetime, timedelta, timezone
from types import SimpleNamespace
from unittest.mock import AsyncMock, MagicMock, patch, sentinel

# The image build imports transcriber.py without SPEECH_SERVICE_URL (`download-files`).
os.environ.pop("SPEECH_SERVICE_URL", None)

import onprem_stt  # noqa: E402
import transcriber  # noqa: E402
from livekit.agents import (  # noqa: E402
    APIStatusError,
    StopResponse,
    llm,
    stt,
)
from livekit.agents.types import TimedString  # noqa: E402


def make_transcriber(http_client=sentinel.http_client):
    with (
        patch.object(transcriber, "SpeechSidecarSTT", return_value=sentinel.stt) as create_stt,
        patch.object(transcriber.Agent, "__init__", return_value=None) as init_agent,
    ):
        agent = transcriber.Transcriber(
            participant_identity="participant-id",
            channel_id="channel-id",
            http_client=http_client,
            vad=sentinel.vad,
            speech_service_url="http://speech.test:8140",
        )
    return agent, create_stt, init_agent


def recording_http_client():
    http_client = MagicMock()
    http_client.post = AsyncMock(return_value=MagicMock())
    return http_client


def posted_segments(http_client):
    return [call.kwargs["json"] for call in http_client.post.call_args_list]


def final_transcript(text, start, end):
    """A FINAL whose words span `start`..`end` seconds of the STT stream."""
    words = [
        TimedString(word, start_time=start, end_time=end) for word in text.split()
    ]
    return stt.SpeechEvent(
        type=stt.SpeechEventType.FINAL_TRANSCRIPT,
        alternatives=[stt.SpeechData(language="pt", text=text, words=words)],
    )


async def receive_final(agent, event):
    """Run one FINAL through the agent's stt_node, as the session would."""

    async def provider_stt_node(self, audio, model_settings):
        yield event

    async def no_audio():
        return
        yield

    with patch.object(transcriber.Agent, "stt_node", provider_stt_node):
        async for _ in agent.stt_node(no_audio(), None):
            pass


async def complete_turn(agent, text):
    message = llm.ChatMessage(role="user", content=[text])
    try:
        await agent.on_user_turn_completed(llm.ChatContext(), message)
    except StopResponse:
        pass


class Clock(datetime):
    """Stands in for the transcriber's `datetime` so tests set "now"."""

    current = datetime(2026, 1, 1, 12, 0, tzinfo=timezone.utc)

    @classmethod
    def now(cls, tz=None):
        return cls.current


class TranscriberConfigurationTest(unittest.TestCase):
    def test_configures_on_prem_sidecar_transcription(self):
        _, create_stt, init_agent = make_transcriber()

        create_stt.assert_called_once_with(
            base_url="http://speech.test:8140",
            vad=sentinel.vad,
            http_client=sentinel.http_client,
            timeout_seconds=transcriber.SPEECH_TIMEOUT_SECONDS,
        )
        init_agent.assert_called_once_with(
            instructions="Transcribe user speech.",
            stt=sentinel.stt,
        )


class SegmentTimingTest(unittest.TestCase):
    def setUp(self):
        patcher = patch.object(transcriber, "datetime", Clock)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.start = Clock.current

    def at(self, seconds):
        return self.start + timedelta(seconds=seconds)

    def test_segment_spans_the_utterances_vad_bounds(self):
        http_client = recording_http_client()
        agent, _, _ = make_transcriber(http_client)

        async def run():
            # The sidecar's one word spans the VAD utterance, 10 s to 12 s.
            Clock.current = self.at(12)
            await receive_final(agent, final_transcript("bom dia a todos", 10.0, 12.0))
            await complete_turn(agent, "bom dia a todos")

        asyncio.run(run())

        [segment] = posted_segments(http_client)
        self.assertEqual(segment["startedAt"], self.at(10).isoformat())
        self.assertEqual(segment["endedAt"], self.at(12).isoformat())

    def test_turn_keeps_its_length_when_the_next_turn_starts_during_decoding(self):
        http_client = recording_http_client()
        agent, _, _ = make_transcriber(http_client)

        async def run():
            # The next speaker starts at 12.6 s; the first turn's text arrives
            # only after decoding, at 13 s.
            Clock.current = self.at(13)
            await receive_final(agent, final_transcript("primeira frase", 10.0, 12.0))
            await complete_turn(agent, "primeira frase")
            Clock.current = self.at(14.5)
            await receive_final(agent, final_transcript("segunda frase", 12.6, 14.0))
            await complete_turn(agent, "segunda frase")

        asyncio.run(run())

        first, second = posted_segments(http_client)
        for segment, length in ((first, 2.0), (second, 1.4)):
            started = datetime.fromisoformat(segment["startedAt"])
            ended = datetime.fromisoformat(segment["endedAt"])
            self.assertAlmostEqual((ended - started).total_seconds(), length)
        self.assertLess(first["endedAt"], second["startedAt"])


class DiarizedSpeakerTest(unittest.TestCase):
    def test_turn_too_short_to_embed_keeps_the_previous_speaker(self):
        http_client = recording_http_client()
        agent, _, _ = make_transcriber(http_client)
        embeddings = [[1.0, 0.0, 0.0], None]

        async def complete_turns():
            with patch.object(
                agent,
                "_compute_voice_embedding",
                AsyncMock(side_effect=embeddings),
            ):
                for text in ("first long turn", "yeah"):
                    await complete_turn(agent, text)

        asyncio.run(complete_turns())

        posted = posted_segments(http_client)
        self.assertEqual([segment["content"] for segment in posted], ["first long turn", "yeah"])
        self.assertIsNotNone(posted[0]["diarizedSpeakerId"])
        self.assertEqual(posted[1]["diarizedSpeakerId"], posted[0]["diarizedSpeakerId"])


def _stream(sidecar, sent):
    return SimpleNamespace(
        _sidecar=sidecar,
        _conn_options=sentinel.options,
        _event_ch=SimpleNamespace(send_nowait=sent.append),
    )


class UtteranceTimingTest(unittest.TestCase):
    def test_final_carries_one_word_spanning_the_vad_utterance(self):
        sidecar = SimpleNamespace(
            _recognize_impl=AsyncMock(
                return_value=stt.SpeechEvent(
                    type=stt.SpeechEventType.FINAL_TRANSCRIPT,
                    alternatives=[stt.SpeechData(language="de", text="Guten Morgen")],
                )
            )
        )
        sent: list[stt.SpeechEvent] = []
        stream = _stream(sidecar, sent)
        event = SimpleNamespace(
            timestamp=12.0, silence_duration=0.5, speech_duration=3.0, frames=sentinel.frames
        )

        asyncio.run(onprem_stt._UtteranceStream._transcribe(stream, event))

        sidecar._recognize_impl.assert_awaited_once_with(
            sentinel.frames, conn_options=sentinel.options
        )
        [final] = sent
        [word] = final.alternatives[0].words
        self.assertEqual(final.type, stt.SpeechEventType.FINAL_TRANSCRIPT)
        self.assertEqual(word, "Guten Morgen")
        self.assertEqual((word.start_time, word.end_time), (8.5, 11.5))

    def test_refused_utterance_is_skipped_without_closing_the_stream(self):
        sidecar = SimpleNamespace(
            _recognize_impl=AsyncMock(
                side_effect=APIStatusError("refused", status_code=413, body="")
            )
        )
        sent: list[stt.SpeechEvent] = []
        event = SimpleNamespace(
            timestamp=12.0, silence_duration=0.5, speech_duration=3.0, frames=sentinel.frames
        )

        asyncio.run(onprem_stt._UtteranceStream._transcribe(_stream(sidecar, sent), event))

        self.assertEqual(sent, [])

    def test_noise_burst_is_not_sent(self):
        sidecar = SimpleNamespace(_recognize_impl=AsyncMock())
        event = SimpleNamespace(
            timestamp=2.0, silence_duration=0.55, speech_duration=0.1, frames=sentinel.frames
        )

        asyncio.run(onprem_stt._UtteranceStream._transcribe(_stream(sidecar, []), event))

        sidecar._recognize_impl.assert_not_awaited()


if __name__ == "__main__":
    unittest.main()
