package fr.sncf.osrd.envelope

interface EnvelopeInterpolate : EnvelopeTimeInterpolate, EnvelopeSpeedInterpolate {

    data class LocatedEnvelope(
        val envelope: Envelope,
        val startOffset: Double,
        val startTime: Double
    )

    fun getEnvelopeAt(position: Double, searchLeft: Boolean): LocatedEnvelope?
}
