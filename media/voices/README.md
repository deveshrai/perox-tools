# Voices

`p244.wav`: about 15 seconds of speaker p244 (female, 22, Manchester) from the CSTR VCTK
Corpus, University of Edinburgh, which Chatterbox speaks the narration in (Rivet's
voice since Part 1). The corpus is licensed CC BY 4.0
(https://datashare.ed.ac.uk/handle/10283/3443); every video's description credits it,
which `make_video.py`'s `description()` adds.

Other VCTK speakers can be fetched the same way (record.py takes `--ref`); the
Hugging Face mirror `sanchit-gandhi/vctk` serves single recordings through its dataset
viewer's `filter` endpoint, so the whole corpus never needs downloading.
